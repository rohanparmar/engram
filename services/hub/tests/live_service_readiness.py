"""Check local service readiness and withdrawal against a disposable PostgreSQL fixture."""
import os
import socket
import subprocess
import tempfile
import time
import unittest
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BINS = ROOT / "target/debug"


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def status(url):
    try:
        with urllib.request.urlopen(url, timeout=3) as r:
            return r.status
    except urllib.error.HTTPError as e:
        return e.code


class ReadinessTests(unittest.TestCase):
    def test_inspector_compose_database_alias(self):
        with tempfile.TemporaryDirectory() as directory:
            hp = port()
            base = {k: v for k, v in os.environ.items() if not k.startswith("ENGRAM_")}
            p = subprocess.Popen([BINS / "engram-http", "--dev-insecure-loopback", "--bind",
                                  f"127.0.0.1:{hp}", "--db", str(Path(directory) / "edge.sqlite")],
                                 env=base, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            try:
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline:
                    if p.poll() is not None:
                        self.fail(p.stderr.read())
                    try:
                        self.assertEqual(status(f"http://127.0.0.1:{hp}/healthz"), 200)
                        return
                    except urllib.error.URLError:
                        time.sleep(0.05)
                self.fail("timed out waiting for Inspector")
            finally:
                p.terminate()
                p.wait(timeout=5)
                p.stderr.close()

    def test_worker_and_hub_report_database_state(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        d = Path(tmp.name)
        data = str(d / "pg")
        subprocess.run(["initdb", "-D", data, "-U", "postgres", "--no-locale"],
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
        subprocess.run(["pg_ctl", "-D", data, "-l", str(d / "log"), "-o",
                        f"-k {d} -p 54938 -c listen_addresses=''", "-w", "start"],
                       check=True, stdout=subprocess.DEVNULL)
        self.addCleanup(subprocess.run, ["pg_ctl", "-D", data, "-m", "fast", "-w", "stop"],
                        check=True, stdout=subprocess.DEVNULL)
        def sql(script):
            subprocess.run(["psql", "-Xq", "-h", str(d), "-p", "54938", "-U", "postgres",
                            "-v", "ON_ERROR_STOP=1", "-d", "postgres"], input=script,
                           text=True, check=True)
        sql("""
            CREATE ROLE engram_app;
            CREATE SCHEMA engram;
            CREATE TABLE engram.site_event_local_policy(tenant_id uuid, site_id uuid,
                policy_snapshot_sha256 bytea, policy_epoch numeric, exact_policy bytea,
                admission_scope text, purpose_scope text[], PRIMARY KEY(tenant_id,site_id));
            CREATE TABLE engram.events(event_id uuid);
            CREATE TABLE engram.event_projection_outbox(event_id uuid);
            CREATE TABLE engram.event_admission_records(event_id uuid);
            CREATE TABLE engram.claims(claim_contract_version integer);
            CREATE TABLE engram.beliefs_current(stable_belief_key_bytes bytea);
            CREATE TABLE engram.belief_history(replay_input_validator_count integer);
            CREATE TABLE engram.belief_projection_outbox(belief_history_id uuid);
            GRANT USAGE ON SCHEMA engram TO engram_app;
            GRANT SELECT ON ALL TABLES IN SCHEMA engram TO engram_app;
            GRANT INSERT ON engram.site_event_local_policy TO engram_app;
        """)
        base = {k: v for k, v in os.environ.items() if not k.startswith("ENGRAM_")}
        ids = [f"01920000-0000-7000-8000-{n:012x}" for n in range(1, 6)]
        # Exercise the exact compose URL spelling without echoing credentials.
        dsn = f"postgresql://postgres:test-password@/postgres?host={d}&port=54938"
        worker_env = dict(base, ENGRAM_DATABASE_URL=dsn, ENGRAM_TENANT_ID=ids[0],
                          ENGRAM_SITE_ID=ids[1], ENGRAM_ACTOR_ID=ids[2], ENGRAM_PURPOSE="readiness")
        def ready():
            result = subprocess.run([BINS / "engram-projection-engine", "--check-ready"],
                                    env=worker_env, capture_output=True, text=True, timeout=5)
            self.assertNotIn("test-password", result.stdout + result.stderr)
            return result
        result = ready()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "ready")
        hp = port()
        hub_env = dict(base, ENGRAM_HUB_LOCAL_DATABASE_URL=dsn,
                       ENGRAM_HUB_LOCAL_HTTP_BIND=f"127.0.0.1:{hp}", ENGRAM_HUB_LOCAL_PURPOSE="readiness")
        for name, value in zip(["TENANT_ID","SITE_ID","PRINCIPAL_ID","ROBOT_ID","ROBOT_BOOT_ID"], ids):
            hub_env[f"ENGRAM_HUB_LOCAL_{name}"] = value
        p = subprocess.Popen([BINS / "engram-hub-local", "--bind", "127.0.0.1:0",
                              "--dev-insecure-loopback"], env=hub_env, stderr=subprocess.PIPE,
                             stdout=subprocess.DEVNULL, text=True)
        def stop():
            p.terminate()
            p.wait(timeout=5)
            p.stderr.close()
        self.addCleanup(stop)
        url = f"http://127.0.0.1:{hp}/healthz"
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            if p.poll() is not None:
                self.fail(p.stderr.read())
            try:
                self.assertEqual(status(url), 200)
                break
            except urllib.error.URLError:
                time.sleep(0.05)
        else:
            self.fail("timed out waiting for Hub readiness")
        sql("REVOKE SELECT ON engram.events, engram.belief_history FROM engram_app;")
        self.assertEqual(status(url), 503)
        self.assertNotEqual(ready().returncode, 0)
        sql("GRANT SELECT ON engram.events, engram.belief_history TO engram_app;")
        self.assertEqual(status(url), 200)
        self.assertEqual(ready().returncode, 0)


if __name__ == "__main__":
    unittest.main()
