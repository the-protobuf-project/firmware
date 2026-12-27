// lock_test.cpp: HOW the general rows come first. It reads the real lock files of locks/ (made by generate.sh) and checks that the lock that started from the
// general lock keeps its two entries byte for byte, and that a run with no lock does not. PREFIX_DIR is this folder, given by CMake.
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

#include "check.hpp"

namespace {
/// The text of a file under this folder; empty when it cannot be read.
std::string Read(const std::string& rel) {
  std::ifstream in(std::string(PREFIX_DIR) + "/" + rel, std::ios::binary);
  std::ostringstream s;
  s << in.rdbuf();
  return s.str();
}
/// The entries of a lock as texts: each starts at a line "  - id:" and ends before the next one.
std::vector<std::string> Entries(const std::string& lock) {
  std::vector<std::string> out;
  const std::string mark = "  - id: ";
  for (std::size_t at = lock.find(mark); at != std::string::npos;) {
    const std::size_t next = lock.find(mark, at + 1);
    out.push_back(lock.substr(at, next == std::string::npos ? std::string::npos : next - at));
    at = next;
  }
  return out;
}
/// The 8-digit value after "digest: " in an entry.
std::string Digest(const std::string& entry) {
  const std::size_t at = entry.find("digest: ");
  return at == std::string::npos ? "" : entry.substr(at + 8, 8);
}
}  // namespace

TEST(lock_that_starts_from_the_general_lock_appends_the_product_rows) {
  const std::vector<std::string> general = Entries(Read("locks/general.link.lock"));
  const std::vector<std::string> product = Entries(Read("locks/product.link.lock"));
  const std::vector<std::string> other = Entries(Read("locks/other.link.lock"));
  CHECK_EQ(general.size(), 2u);
  CHECK_EQ(product.size(), 4u);
  CHECK_EQ(other.size(), 3u);
  CHECK(product.size() == 4 && product[0] == general[0] && product[1] == general[1]);  // the general entries: same ids, hashes and digests
  CHECK(other.size() == 3 && other[0] == general[0] && other[1] == general[1]);
  CHECK(product.size() == 4 && product[2].find("acme.parking.v1.Parking.GetDistance") != std::string::npos);
  CHECK(other.size() == 3 && other[2].find("acme.other.v1.Other.Calibrate") != std::string::npos);
  CHECK(product.size() == 4 && other.size() == 3 && Digest(product[2]) != Digest(other[2]));  // row 3 differs, so the tables diverge
}

TEST(lock_made_with_no_general_lock_puts_the_product_rows_first) {
  const std::vector<std::string> general = Entries(Read("locks/general.link.lock"));
  const std::vector<std::string> fresh = Entries(Read("locks/fresh-both.link.lock"));
  CHECK_EQ(fresh.size(), 4u);
  CHECK(fresh.size() == 4 && fresh[0].find("acme.parking.v1.Parking.GetDistance") != std::string::npos);  // acme sorts before tpp
  CHECK(fresh.size() == 4 && general.size() == 2 && Digest(fresh[1]) != Digest(general[1]));  // so its prefix of two is not the general table
}

TEST(check_mode_refuses_the_general_lock_for_a_product_run) {
  const std::string refused = Read("locks/check-refused.txt");
  CHECK(refused.find("link.lock is stale") != std::string::npos);
  CHECK(refused.find("acme.parking.v1.Parking.GetDistance would be added") != std::string::npos);
}
