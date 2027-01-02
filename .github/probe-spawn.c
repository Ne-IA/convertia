// The probe for P4.106, question 9. What the app does for a press on "Open folder", without the app: a pipe that closes at exec, fork, in the
// child a second fork, setsid, exec; the parent reads the pipe to its end and waits for the child. THREADS of them begin at the same moment,
// ROUNDS times, while two more threads take and give back memory. Says when nothing moves for 20 seconds.
// spawn <threads> <rounds> <program>
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static pthread_barrier_t begin;
static volatile int done, stop, rounds, failed;
static char *program;

static void one(void) {
  int p[2], status, e = 0;
  if (pipe2(p, O_CLOEXEC)) { __sync_fetch_and_add(&failed, 1); return; }
  pid_t pid = fork();
  if (pid == 0) {
    close(p[0]);
    int null = open("/dev/null", O_RDWR);
    dup2(null, 0), dup2(null, 1), dup2(null, 2);
    pid_t second = fork();
    if (second > 0) _exit(0);
    if (second == 0) {
      setsid();
      execlp(program, program, "/a/folder/", (char *)NULL);
    }
    e = errno;
    if (write(p[1], &e, sizeof e) < 0) _exit(2);
    _exit(1);
  }
  close(p[1]);
  if (pid < 0) __sync_fetch_and_add(&failed, 1);
  while (read(p[0], &e, sizeof e) > 0) {}
  close(p[0]);
  if (pid > 0) waitpid(pid, &status, 0);
}

static void *press(void *_) {
  for (int r = 0; r < rounds; r++) {
    pthread_barrier_wait(&begin);
    one();
    __sync_fetch_and_add(&done, 1);
  }
  return _;
}

static void *busy(void *_) {
  while (!stop) { volatile char *m = malloc(1000 + rand() % 200000); m[0] = 1; free((void *)m); }
  return _;
}

int main(int argc, char **argv) {
  if (argc != 4) return 2;
  int threads = atoi(argv[1]);
  rounds = atoi(argv[2]);
  program = argv[3];
  pthread_t t;
  pthread_barrier_init(&begin, NULL, threads);
  pthread_create(&t, NULL, busy, NULL), pthread_create(&t, NULL, busy, NULL);
  for (int i = 0; i < threads; i++) if (pthread_create(&t, NULL, press, NULL)) { puts("no thread"); return 2; }
  time_t start = time(NULL), moved = start;
  int seen = 0;
  while (done < threads * rounds) {
    usleep(50000);
    if (done != seen) seen = done, moved = time(NULL);
    if (time(NULL) - moved > 20) {
      printf("STOOD STILL after %d of %d calls (round %d)\n", seen, threads * rounds, seen / threads);
      return 1;
    }
  }
  stop = 1;
  printf("all %d calls in %ld s, %d failed\n", done, (long)(time(NULL) - start), failed);
  return 0;
}
