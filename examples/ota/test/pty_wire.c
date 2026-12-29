/* pty_wire: joins two pseudo-terminals into one wire, so that a device program and a host program can each open a tty and talk. It prints "A_SLAVE B_SLAVE" on
 * one line of stdout, then copies the bytes of each side to the other until it is killed. With --garbage it first writes some boot text to B (what an ESP32 prints
 * before Link starts) ahead of the first bytes that come from A. With --solo it makes only the B side and swallows what B writes (nobody answers). */
#define _XOPEN_SOURCE 700
#define _DARWIN_C_SOURCE 1  /* cfmakeraw on macOS */
#define _DEFAULT_SOURCE 1   /* and on glibc */
#include <fcntl.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <termios.h>
#include <unistd.h>

/* Opens a pseudo-terminal master, makes its slave raw, writes the slave's path into name (cap bytes) and returns the master, or -1. */
static int OpenPty(char *name, size_t cap) {
  int fd = posix_openpt(O_RDWR | O_NOCTTY);
  if (fd < 0 || grantpt(fd) != 0 || unlockpt(fd) != 0) return -1;
  const char *slave = ptsname(fd);
  if (slave == NULL || strlen(slave) >= cap) return -1;
  strcpy(name, slave);
  int s = open(slave, O_RDWR | O_NOCTTY); /* held open, so that the master never sees a hang-up */
  if (s < 0) return -1;
  struct termios t;
  if (tcgetattr(s, &t) != 0) return -1;
  cfmakeraw(&t);
  tcsetattr(s, TCSANOW, &t);
  return fd;
}

/* Copies what is readable from in to out; returns 0 at once if nothing is. */
static void Copy(int in, int out) {
  char buf[256];
  ssize_t n = read(in, buf, sizeof buf);
  if (n > 0) (void)!write(out, buf, (size_t)n);
}

/* Runs the wire; the arguments are --garbage or --solo (see the top). */
int main(int argc, char **argv) {
  int garbage = argc > 1 && strcmp(argv[1], "--garbage") == 0;
  int solo = argc > 1 && strcmp(argv[1], "--solo") == 0;
  char na[256] = "-", nb[256];
  int a = solo ? -1 : OpenPty(na, sizeof na);
  int b = OpenPty(nb, sizeof nb);
  if ((!solo && a < 0) || b < 0) return 1;
  printf("%s %s\n", na, nb);
  fflush(stdout);
  struct pollfd p[2] = {{a, POLLIN, 0}, {b, POLLIN, 0}};
  for (;;) {
    if (poll(p, 2, -1) < 0) return 1;
    if (!solo && (p[0].revents & POLLIN)) {
      if (garbage) {
        static const char boot[] = "\xff\x00rst:0x1 (POWERON),boot:0x8\r\nESP-ROM:esp32s3-20210327\r\nBuild:Mar 27 2021\r\n\x7e\x7e\x01\x02\x03\r\n";
        (void)!write(b, boot, sizeof boot - 1);
        garbage = 0;
      }
      Copy(a, b);
    }
    if (p[1].revents & POLLIN) {
      if (solo) {
        char buf[256];
        (void)!read(b, buf, sizeof buf);
      } else {
        Copy(b, a);
      }
    }
    if ((p[0].revents | p[1].revents) & (POLLHUP | POLLERR)) usleep(1000);
  }
}
