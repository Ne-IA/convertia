// The probe for P4.106, question 9. Stands for a drive that has stopped answering. Loaded into the app and into what it starts (LD_PRELOAD).
// The folder it speaks for and its state lie in a mapped file, so the run can change them at any time: 0 well, 1 silent until the state
// changes. An account without rights has no other way to get such a drive on Linux.
#define _GNU_SOURCE
#include <dirent.h>
#include <dlfcn.h>
#include <fcntl.h>
#include <limits.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

struct state { volatile int mode; volatile int waiting; volatile int asked; char at[4000]; };
static struct state *s;

__attribute__((constructor)) static void start(void) {
  const char *where = getenv("DRIVE");
  int f = where ? open(where, O_RDWR) : -1;
  if (f < 0) return;
  void *m = mmap(0, sizeof(struct state), PROT_READ | PROT_WRITE, MAP_SHARED, f, 0);
  if (m != MAP_FAILED) s = m;
  close(f);
}

// Waits as long as the drive is silent, when the path lies on it.
static void look(const char *path) {
  size_t n;
  if (!s || !s->mode || !path || !(n = strlen(s->at)) || strncmp(path, s->at, n) || (path[n] && path[n] != '/')) return;
  __sync_fetch_and_add(&s->asked, 1);
  __sync_fetch_and_add(&s->waiting, 1);
  while (s->mode == 1) usleep(20000);
  __sync_fetch_and_sub(&s->waiting, 1);
}
#define REAL(name) static __typeof__(name) *real; if (!real) real = dlsym(RTLD_NEXT, #name)

int statx(int d, const char *restrict p, int f, unsigned m, struct statx *restrict b) { REAL(statx); look(p); return real(d, p, f, m, b); }
int stat(const char *restrict p, struct stat *restrict b) { REAL(stat); look(p); return real(p, b); }
int lstat(const char *restrict p, struct stat *restrict b) { REAL(lstat); look(p); return real(p, b); }
int stat64(const char *restrict p, struct stat64 *restrict b) { REAL(stat64); look(p); return real(p, b); }
int lstat64(const char *restrict p, struct stat64 *restrict b) { REAL(lstat64); look(p); return real(p, b); }
int fstatat(int d, const char *restrict p, struct stat *restrict b, int f) { REAL(fstatat); look(p); return real(d, p, b, f); }
int access(const char *p, int m) { REAL(access); look(p); return real(p, m); }
int faccessat(int d, const char *p, int m, int f) { REAL(faccessat); look(p); return real(d, p, m, f); }
ssize_t readlink(const char *restrict p, char *restrict b, size_t n) { REAL(readlink); look(p); return real(p, b, n); }
char *realpath(const char *restrict p, char *restrict b) { REAL(realpath); look(p); return real(p, b); }
DIR *opendir(const char *p) { REAL(opendir); look(p); return real(p); }
int open(const char *p, int f, ...) { REAL(open); va_list a; va_start(a, f); int m = va_arg(a, int); va_end(a); look(p); return real(p, f, m); }
int open64(const char *p, int f, ...) { REAL(open64); va_list a; va_start(a, f); int m = va_arg(a, int); va_end(a); look(p); return real(p, f, m); }
int openat(int d, const char *p, int f, ...) { REAL(openat); va_list a; va_start(a, f); int m = va_arg(a, int); va_end(a); look(p); return real(d, p, f, m); }
int openat64(int d, const char *p, int f, ...) { REAL(openat64); va_list a; va_start(a, f); int m = va_arg(a, int); va_end(a); look(p); return real(d, p, f, m); }
