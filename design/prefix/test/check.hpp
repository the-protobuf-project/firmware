// check.hpp: the tests' own tiny harness (no googletest): TEST registers a named test, CHECK counts a failed check, main.cpp runs every test and prints PASS or FAIL for each.
#ifndef TPP_PREFIX_TEST_CHECK_HPP_
#define TPP_PREFIX_TEST_CHECK_HPP_

#include <cstdio>
#include <vector>

namespace prefix_check {
/// A test: its name and its function.
struct Entry { const char* name; void (*fn)(); };
/// The list of tests, filled before main by TEST.
inline std::vector<Entry>& all() { static std::vector<Entry> v; return v; }
/// The number of failed checks so far.
inline int& failures() { static int n = 0; return n; }
/// Registers a test.
struct Add { Add(const char* name, void (*fn)()) { all().push_back({name, fn}); } };
}  // namespace prefix_check

#define CHECK(c) do { if (!(c)) { std::printf("  FAIL %s:%d: %s\n", __FILE__, __LINE__, #c); ++prefix_check::failures(); } } while (0)
#define CHECK_EQ(a, b) CHECK((a) == (b))
#define TEST(name) static void name(); static prefix_check::Add name##_add(#name, name); static void name()
/// A line of what the application was told or saw (the "show" of this sketch): printed, never checked by itself.
#define SHOW(...) (std::printf("  [show] " __VA_ARGS__), std::printf("\n"))

#endif  // TPP_PREFIX_TEST_CHECK_HPP_
