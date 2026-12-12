#define _GNU_SOURCE
#define _DARWIN_C_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

static _Atomic unsigned long failures;

static int fail_stage_directory_sync(int fd) {
    const char *fault = getenv("MYNA_JOURNAL_DURABILITY_FAULT");
    if (!fault || access(fault, F_OK)) return 0;
    struct stat metadata;
    if (fstat(fd, &metadata) || !S_ISDIR(metadata.st_mode)) return 0;
    char path[4096];
#ifdef __APPLE__
    if (fcntl(fd, F_GETPATH, path)) return 0;
#else
    char link[64];
    snprintf(link, sizeof(link), "/proc/self/fd/%d", fd);
    ssize_t link_length = readlink(link, path, sizeof(path) - 1);
    if (link_length < 0) return 0;
    path[link_length] = '\0';
#endif
    FILE *control = fopen(fault, "rb");
    if (!control) return 0;
    char target[4096];
    size_t target_length = fread(target, 1, sizeof(target) - 1, control);
    fclose(control);
    target[target_length] = '\0';
    if (target_length && target[0] == '/') {
        if (strcmp(path, target)) return 0;
    } else {
        size_t length = strlen(path);
        if (length < 6 || strcmp(path + length - 6, "/store") ||
            !strstr(path, ".myna-transaction-")) return 0;
    }
    atomic_fetch_add(&failures, 1);
    errno = EIO;
    return 1;
}

#ifdef __APPLE__
static int replacement_fsync(int fd) {
    if (fail_stage_directory_sync(fd)) return -1;
    return fsync(fd);
}

/* Rust's sync_all uses F_FULLFSYNC on macOS, including for directories. */
static int replacement_fcntl(int fd, int command, ...) {
    if (command == F_FULLFSYNC || command == F_BARRIERFSYNC) {
        if (fail_stage_directory_sync(fd)) return -1;
        return fcntl(fd, command);
    }
    switch (command) {
        case F_GETFD: case F_GETFL: case F_GETOWN:
        case F_GETPROTECTIONCLASS: case F_GETNOSIGPIPE:
        case F_GETPROTECTIONLEVEL: case F_GETLEASE:
            return fcntl(fd, command);
    }
    va_list arguments;
    va_start(arguments, command);
    int result;
    switch (command) {
        case F_DUPFD: case F_DUPFD_CLOEXEC: case F_SETFD: case F_SETFL:
        case F_SETOWN: case F_RDAHEAD: case F_NOCACHE: case F_GLOBAL_NOCACHE:
        case F_SETNOSIGPIPE: case F_SETPROTECTIONCLASS:
            result = fcntl(fd, command, va_arg(arguments, int));
            break;
        default:
            result = fcntl(fd, command, va_arg(arguments, void *));
            break;
    }
    va_end(arguments);
    return result;
}

#define INTERPOSE(replacement, original) \
    __attribute__((used)) static struct { const void *replacement; const void *original; } \
    interpose_##original __attribute__((section("__DATA,__interpose"))) = { \
        (const void *)(uintptr_t)&replacement, (const void *)(uintptr_t)&original };
INTERPOSE(replacement_fsync, fsync)
INTERPOSE(replacement_fcntl, fcntl)
#else
int fsync(int fd) {
    if (fail_stage_directory_sync(fd)) return -1;
    int (*original)(int) = (int (*)(int))dlsym(RTLD_NEXT, "fsync");
    if (!original) { errno = ENOSYS; return -1; }
    return original(fd);
}
#endif

__attribute__((destructor)) static void report_failures(void) {
    fprintf(stderr, "MYNA_DURABILITY_INJECTED_TOTAL=%lu\n", atomic_load(&failures));
}
