// Linux. A small launcher keeps the Python driver's RSS out of the child peak.
#define _GNU_SOURCE
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static double ms(struct timeval t) { return t.tv_sec * 1000.0 + t.tv_usec / 1000.0; }
int main(int argc, char **argv) {
    if (argc < 2) return 2;
    struct timespec start, end;
    struct rusage r;
    int status;
    clock_gettime(CLOCK_MONOTONIC, &start);
    pid_t pid = fork();
    if (pid < 0) return 3;
    if (pid == 0) {
        execvp(argv[1], &argv[1]);
        _exit(127);
    }
    if (wait4(pid, &status, 0, &r) < 0) return 4;
    clock_gettime(CLOCK_MONOTONIC, &end);
    if (!WIFEXITED(status) || WEXITSTATUS(status)) return 5;
    fprintf(stderr, "\nwall_ms=%.3f cpu_ms=%.3f rss_kib=%ld minor_faults=%ld major_faults=%ld\n",
            (end.tv_sec-start.tv_sec)*1000.0 + (end.tv_nsec-start.tv_nsec)/1e6,
            ms(r.ru_utime)+ms(r.ru_stime), r.ru_maxrss, r.ru_minflt, r.ru_majflt);
}
