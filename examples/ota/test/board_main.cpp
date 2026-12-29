// board_main.cpp: the fake board as a program on a serial line, with the real clock, for the test of the real sender (e2e.sh).
//   ota_board --image N FILE    writes the test image of version N
//   ota_board PTY               a board with version 1, until it is killed. It trusts the TEST key of RFC 6979 and nothing else, so it is no example for a product.
#include <cstdio>
#include <cstdlib>
#include <cstring>

#include "fake_board.hpp"
#include "link/drivers/serial/serial.hpp"
#include "link/platforms/os/os.h"

using namespace ota_test;

int main(int argc, char** argv) {
  if (argc == 4 && std::strcmp(argv[1], "--image") == 0) {
    const auto image = MakeImage(std::atoi(argv[2]));
    std::FILE* f = std::fopen(argv[3], "wb");
    const bool ok = f != nullptr && std::fwrite(image.data(), 1, image.size(), f) == image.size();
    return f != nullptr && std::fclose(f) == 0 && ok ? 0 : 1;
  }
  if (argc != 2) return std::fputs("usage: ota_board PTY | ota_board --image N FILE\n", stderr), 2;
  static FakeBoard board([](void* path, otalight::LinkStore& store) { return tpp::link::serial::Connect(store, static_cast<const char*>(path), otalight::LinkConfig()); }, nullptr, argv[1]);
  if (!board.Flash(MakeImage(1), tpp_os_now_ms())) return std::fputs("ota_board: did not start\n", stderr), 1;
  tpp_os_signal nap;
  if (tpp_os_signal_init(&nap) != TPP_LINK_OK) return 1;
  for (;;) {
    board.Round(tpp_os_now_ms());
    (void)tpp_os_signal_wait(&nap, tpp_os_now_ms() + 1);
  }
}
