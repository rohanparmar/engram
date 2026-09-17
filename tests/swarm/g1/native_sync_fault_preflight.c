/* Actual macOS fcntl forwarding and one-shot injection; synthetic file bytes. */
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/param.h>
#include <sys/stat.h>
#include <unistd.h>

#define CHECK(expr)                                                \
  do {                                                             \
    if (!(expr)) {                                                 \
      fprintf(stderr, "preflight:%d errno=%d\n", __LINE__, errno); \
      return 1;                                                    \
    }                                                              \
  } while (0)

int main(int argc, char** argv) {
  CHECK(argc == 4);
  const char* uuid = "01940000-0000-7000-8000-000000000001";
  const char payload[] = "complete synthetic report preimage";
  const char* mode = argv[3];
  int directory = open(argv[1], O_RDONLY | O_DIRECTORY | O_NOFOLLOW);
  CHECK(directory >= 0);
  struct stat info;
  CHECK(fstat(directory, &info) == 0);
  char name[80];
  CHECK(snprintf(name, sizeof(name), "%s-1.pb", uuid) > 0);
  int report = openat(directory, name, O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW, 0600);
  CHECK(report >= 0);
  CHECK(write(report, payload, sizeof(payload)) == (ssize_t)sizeof(payload));
  errno = 0;
  CHECK(fcntl(-1, F_GETFD) == -1 && errno == EBADF);
  int flags = fcntl(report, F_GETFD);
  CHECK(flags >= 0);
  CHECK(fcntl(report, F_SETFD, flags | FD_CLOEXEC) == 0);
  CHECK((fcntl(report, F_GETFD) & FD_CLOEXEC) != 0);
  char path[MAXPATHLEN];
  CHECK(fcntl(report, F_GETPATH, path) == 0);
  CHECK(strstr(path, name) != NULL);
  CHECK(fcntl(report, F_FULLFSYNC) == 0);
  if (strcmp(mode, "missing-report") == 0) CHECK(unlinkat(directory, name, 0) == 0);
  if (strcmp(mode, "no-marker") != 0) {
    int marker = open(argv[2], O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, 0600);
    CHECK(marker >= 0);
    char record[180];
    int length = snprintf(record, sizeof(record), "%ju %ju %ju %s\n",
                          (uintmax_t)getpid() + (strcmp(mode, "wrong-pid") == 0),
                          (uintmax_t)info.st_dev + (strcmp(mode, "wrong-device") == 0),
                          (uintmax_t)info.st_ino + (strcmp(mode, "wrong-inode") == 0), uuid);
    CHECK(length > 0 && length < (int)sizeof(record));
    CHECK(write(marker, record, length) == length);
    if (strcmp(mode, "nonprivate-marker") == 0) CHECK(fchmod(marker, 0644) == 0);
    CHECK(close(marker) == 0);
  }
  errno = 0;
  int result = fcntl(directory, F_FULLFSYNC);
  int observed_errno = errno;
  if (strcmp(mode, "armed") == 0)
    CHECK(result == -1 && observed_errno == EIO);
  else
    CHECK(result == 0);
  char actual[sizeof(payload)];
  CHECK(pread(report, actual, sizeof(actual), 0) == (ssize_t)sizeof(actual));
  CHECK(memcmp(actual, payload, sizeof(payload)) == 0);
  CHECK(fcntl(directory, F_FULLFSYNC) == 0);
  CHECK(close(report) == 0 && close(directory) == 0);
  printf(
      "{\"case\":\"%s\",\"first_result\":%d,\"first_errno\":%d,\"second_sync\":0,\"full_bytes\":%"
      "zu}\n",
      mode, result, observed_errno, sizeof(payload));
  return 0;
}
