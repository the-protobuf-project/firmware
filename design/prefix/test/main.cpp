// main.cpp: runs every registered test and prints PASS or FAIL for each; the exit code is 1 when any check failed.
#include "check.hpp"

int main() {
  std::setvbuf(stdout, nullptr, _IONBF, 0);  // a crash must not eat the lines before it
  int failed = 0;
  for (const prefix_check::Entry& t : prefix_check::all()) {
    const int before = prefix_check::failures();
    std::printf("RUN  %s\n", t.name);
    t.fn();
    const bool ok = prefix_check::failures() == before;
    std::printf("%s %s\n", ok ? "PASS" : "FAIL", t.name);
    failed += ok ? 0 : 1;
  }
  std::printf("%d of %zu tests failed\n", failed, prefix_check::all().size());
  return failed == 0 ? 0 : 1;
}
