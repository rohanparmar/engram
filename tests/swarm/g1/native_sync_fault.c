/* Original test-only Apple arm64 interposer; no production hook or copied SDK code.
 * Marker: pid dev ino canonical-execution-UUIDv7\n, outside the delivery directory.
 */
#if !defined(__APPLE__) || !defined(__aarch64__)
#error "This controlled injector requires Apple arm64."
#endif
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/param.h>
#include <sys/stat.h>
#include <unistd.h>

static int owned(const struct stat *s, int directory) {
    return s->st_uid == geteuid() && (s->st_mode & 0777) == (directory ? 0700 : 0600)
        && (directory ? S_ISDIR(s->st_mode) : S_ISREG(s->st_mode) && s->st_nlink == 1);
}

static int uuid7(const char *text) {
    if (strlen(text) != 36 || text[14] != '7' || !strchr("89ab", text[19])) return 0;
    for (size_t i = 0; i < 36; ++i) {
        if (i == 8 || i == 13 || i == 18 || i == 23) { if (text[i] != '-') return 0; }
        else if (!strchr("0123456789abcdef", text[i])) return 0;
    }
    return 1;
}

/* Called by veneer before interpreting varargs; errno survives forwarding. */
__attribute__((visibility("hidden")))
int engram_sync_fault_should_fail(int fd, int command) {
    if (command != F_FULLFSYNC) return 0;
    int saved_errno = errno, result = 0, parent_fd = -1, marker_fd = -1, report_fd = -1, receipt_fd = -1;
    DIR *scan = NULL;
    const char *marker = getenv("ENGRAM_SWARM_SYNC_FAULT_MARKER");
    char parent[MAXPATHLEN], canonical[MAXPATHLEN], contents[180], execution[37], extra;
    char report_name[80] = {0}, fired_name[NAME_MAX + 1], receipt[384];
    struct stat directory, parent_stat, marker_stat, current_marker, report_stat;
    uintmax_t pid, device, inode;
    if (!marker || marker[0] != '/' || strlen(marker) >= sizeof(parent)) goto done;
    if (fstat(fd, &directory) || !owned(&directory, 1)) goto done;
    strcpy(parent, marker);
    char *name = strrchr(parent, '/');
    *name++ = '\0';
    if (!*parent || !*name || strlen(name) > NAME_MAX - 6) goto done;
    if (!realpath(parent, canonical) || strcmp(parent, canonical)) goto done;
    parent_fd = open(parent, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
    if (parent_fd < 0 || fstat(parent_fd, &parent_stat) || !owned(&parent_stat, 1)) goto done;
    if (parent_stat.st_dev == directory.st_dev && parent_stat.st_ino == directory.st_ino) goto done;
    marker_fd = openat(parent_fd, name, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
    if (marker_fd < 0 || fstat(marker_fd, &marker_stat) || !owned(&marker_stat, 0)
        || marker_stat.st_size <= 0 || marker_stat.st_size >= (off_t)sizeof(contents)) goto done;
    ssize_t size = read(marker_fd, contents, sizeof(contents) - 1);
    if (size != marker_stat.st_size || memchr(contents, '\0', size)) goto done;
    contents[size] = '\0';
    if (sscanf(contents, "%ju %ju %ju %36s %c", &pid, &device, &inode, execution, &extra) != 4
        || !uuid7(execution) || pid != (uintmax_t)getpid()
        || device != (uintmax_t)directory.st_dev || inode != (uintmax_t)directory.st_ino) goto done;
    int scan_fd = openat(fd, ".", O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
    if (scan_fd < 0) goto done;
    scan = fdopendir(scan_fd);
    if (!scan) { close(scan_fd); goto done; }
    /* 4096 possible journal files plus . and ..; no recursive/unbounded scan. */
    for (unsigned count = 0; count < 4098; ++count) {
        struct dirent *entry = readdir(scan);
        if (!entry) break;
        if (strncmp(entry->d_name, execution, 36) || entry->d_name[36] != '-'
            || strlen(entry->d_name) >= sizeof(report_name)) continue;
        const char *number = entry->d_name + 37;
        char *end;
        errno = 0;
        uintmax_t cursor = strtoumax(number, &end, 10);
        if (number[0] < '1' || number[0] > '9' || errno || !cursor || cursor > UINT64_MAX
            || strcmp(end, ".pb")) continue;
        report_fd = openat(fd, entry->d_name, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
        if (report_fd >= 0 && !fstat(report_fd, &report_stat) && owned(&report_stat, 0)
            && report_stat.st_size > 0 && report_stat.st_size <= 1048576) {
            strcpy(report_name, entry->d_name);
            break;
        }
        if (report_fd >= 0) close(report_fd);
        report_fd = -1;
    }
    if (!*report_name) goto done;
    if (fstatat(parent_fd, name, &current_marker, AT_SYMLINK_NOFOLLOW)
        || current_marker.st_dev != marker_stat.st_dev || current_marker.st_ino != marker_stat.st_ino) goto done;
    snprintf(fired_name, sizeof(fired_name), "%s.fired", name);
    receipt_fd = openat(parent_fd, fired_name, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC, 0600);
    if (receipt_fd < 0) goto done;
    int length = snprintf(receipt, sizeof(receipt),
        "{\"schema\":\"engram.test-directory-sync-fault.v1\",\"pid\":%ju,\"device\":%ju,\"inode\":%ju,\"report_name\":\"%s\",\"report_bytes\":%ju,\"injected_errno\":%d}\n",
        pid, device, inode, report_name, (uintmax_t)report_stat.st_size, EIO);
    if (length <= 0 || length >= (int)sizeof(receipt) || write(receipt_fd, receipt, length) != length
        || fsync(receipt_fd) || unlinkat(parent_fd, name, 0) || fsync(parent_fd)) goto done;
    result = 1;
done:
    if (receipt_fd >= 0) close(receipt_fd);
    if (report_fd >= 0) close(report_fd);
    if (scan) closedir(scan);
    if (marker_fd >= 0) close(marker_fd);
    if (parent_fd >= 0) close(parent_fd);
    errno = result ? EIO : saved_errno;
    return result;
}

/* Apple arm64 passes unnamed arguments on the stack. Restore the original SP
 * before tail-calling fcntl, leaving every integer/pointer/absent vararg intact.
 * A same-image reference to the replacee bypasses this dyld interposition.
 */
extern int engram_test_fcntl(int, int, ...);
__asm__(
    ".text\n.globl _engram_test_fcntl\n.p2align 2\n_engram_test_fcntl:\n"
    "stp x29, x30, [sp, #-32]!\nmov x29, sp\nstp x0, x1, [sp, #16]\n"
    "bl _engram_sync_fault_should_fail\ncbnz w0, 1f\n"
    "ldp x0, x1, [sp, #16]\nldp x29, x30, [sp], #32\nb _fcntl\n"
    "1:\nmov w0, #-1\nldp x29, x30, [sp], #32\nret\n");

__attribute__((used)) static const struct {
    const void *replacement;
    const void *replacee;
} engram_interpose __attribute__((section("__DATA,__interpose"))) = {
    (const void *)(uintptr_t)&engram_test_fcntl, (const void *)(uintptr_t)&fcntl
};
