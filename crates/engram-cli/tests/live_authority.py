"""Exercise the installed correction authority against a disposable local PostgreSQL cluster."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

TENANT, SITE, ACTOR, AUTH, SUBJECT, OTHER = [
    f"01890f47-e7c1-7cc6-8000-{n:012x}" for n in range(1, 7)
]
KEY = "ab" * 32
CONTEXT = (
    f"SET LOCAL ROLE engram_app; SET LOCAL engram.tenant_id='{TENANT}'; "
    f"SET LOCAL engram.site_id='{SITE}'; SET LOCAL engram.actor_id='{ACTOR}'; "
    "SET LOCAL engram.purpose='correction';"
)


def permits(lock, authority=AUTH, signer=KEY, epoch=7, subject=SUBJECT, predicate="owned_by"):
    return (f"SELECT engram_local_authority.permits_correction('{authority}',"
            f"decode('{signer}','hex'),{epoch},'{subject}','{predicate}',{str(lock).lower()});")


class AuthorityTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.env = dict(os.environ, PGHOST=tmp.name, PGPORT="54937", PGUSER="postgres",
                        PGDATABASE="postgres")
        data = str(Path(tmp.name) / "data")
        subprocess.run(["initdb", "-U", "postgres", "-D", data, "--no-locale"], check=True,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        subprocess.run(["pg_ctl", "-D", data, "-l", str(Path(tmp.name) / "log"), "-o",
                        f"-k {tmp.name} -p 54937 -c listen_addresses=''", "-w", "start"],
                       check=True, stdout=subprocess.DEVNULL)
        self.addCleanup(subprocess.run, ["pg_ctl", "-D", data, "-m", "fast", "-w", "stop"],
                        check=True, stdout=subprocess.DEVNULL)
        self.sql("CREATE ROLE engram_app;")
        self.sql((Path(__file__).parents[1] / "sql/local_correction_authority.sql").read_text())
        self.sql(f"INSERT INTO engram_local_authority.authority VALUES "
                 f"('{TENANT}','{SITE}','{AUTH}',decode('{KEY}','hex'),7,true); "
                 f"INSERT INTO engram_local_authority.correction_scope VALUES "
                 f"('{TENANT}','{SITE}','{AUTH}','{ACTOR}','correction','{SUBJECT}','owned_by');")

    def sql(self, command):
        return subprocess.run(["psql", "-XqAt", "-v", "ON_ERROR_STOP=1"], env=self.env,
                              input=command, text=True, capture_output=True, check=True).stdout.strip()

    def test_signed_cli_grant(self):
        dsn = f"host={self.env['PGHOST']} port={self.env['PGPORT']} dbname=postgres user=postgres"
        subprocess.run(["cargo", "test", "-p", "engram-cli", "--test", "correct_cli",
                        "signed_grant_is_checked_before_discovering_a_live_target", "--",
                        "--ignored", "--exact"], check=True,
                       env=dict(self.env, ENGRAM_CLI_AUTHORITY_TEST_DSN=dsn))

    def test_stages_bind_current_issuer_scope_and_epoch(self):
        for lock in (False, True):
            self.assertEqual(self.sql("BEGIN;" + CONTEXT + permits(lock)), "t")
            for wrong in [dict(authority=OTHER), dict(signer="ac"*32), dict(epoch=6),
                          dict(subject=OTHER), dict(predicate="in_room")]:
                self.assertEqual(self.sql("BEGIN;" + CONTEXT + permits(lock, **wrong)), "f")
            for key, value in [("tenant_id", OTHER), ("site_id", OTHER),
                               ("actor_id", OTHER), ("purpose", "other")]:
                self.assertEqual(self.sql("BEGIN;" + CONTEXT +
                                 f"SET LOCAL engram.{key}='{value}';" + permits(lock)), "f")
        with self.assertRaises(subprocess.CalledProcessError):
            self.sql("BEGIN;" + CONTEXT + "UPDATE engram_local_authority.authority SET epoch=8;")

    def session(self):
        p = subprocess.Popen(["psql", "-XqAt", "-v", "ON_ERROR_STOP=1"], env=self.env,
                             text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        def close():
            p.stdin.close()
            p.wait(timeout=5)
            p.stdout.close()
        self.addCleanup(close)
        return p

    def test_revocation_between_discovery_and_commit(self):
        p = self.session()
        p.stdin.write("BEGIN ISOLATION LEVEL READ COMMITTED;" + CONTEXT + permits(False) + "\n")
        p.stdin.flush()
        self.assertEqual(p.stdout.readline().strip(), "t")
        self.sql("UPDATE engram_local_authority.authority SET epoch=8;")
        p.stdin.write(permits(True) + "\n")
        p.stdin.flush()
        self.assertEqual(p.stdout.readline().strip(), "f")

    def test_final_authorization_locks_issuer_and_scope_until_commit(self):
        p = self.session()
        p.stdin.write("BEGIN;" + CONTEXT + permits(True) + "\n")
        p.stdin.flush()
        self.assertEqual(p.stdout.readline().strip(), "t")
        for revoke in ["UPDATE engram_local_authority.authority SET active=false;",
                       "DELETE FROM engram_local_authority.correction_scope;"]:
            with self.assertRaises(subprocess.CalledProcessError) as error:
                self.sql("SET lock_timeout='100ms';" + revoke)
            self.assertIn("lock timeout", error.exception.stderr)
        p.stdin.write("COMMIT; SELECT 1;\n")
        p.stdin.flush()
        self.assertEqual(p.stdout.readline().strip(), "1")
        self.sql("DELETE FROM engram_local_authority.correction_scope;")
        self.assertEqual(self.sql("BEGIN;" + CONTEXT + permits(False)), "f")


if __name__ == "__main__":
    unittest.main()
