// check.hpp: the tests' macros. With googletest or the in-repo minigtest they are theirs; with neither (TPP_FW_PLAIN), plain asserts and a main that runs each test.
#ifndef TPP_FW_TEST_CHECK_HPP_
#define TPP_FW_TEST_CHECK_HPP_

#ifdef TPP_FW_PLAIN
#include <cstdio>
#include <cstdlib>
#include <vector>

namespace tpp_fw_plain {
/// The list of tests, filled before main by TEST.
inline std::vector<void (*)()>& all() { static std::vector<void (*)()> v; return v; }
/// The number of failed checks.
inline int& failures() { static int n = 0; return n; }
/// Registers a test.
struct Add { explicit Add(void (*f)()) { all().push_back(f); } };
}  // namespace tpp_fw_plain
#define TPP_FW_CHECK(c) do { if (!(c)) { std::printf("%s:%d: failed: %s\n", __FILE__, __LINE__, #c); ++tpp_fw_plain::failures(); } } while (0)
#define EXPECT_TRUE(c) TPP_FW_CHECK(c)
#define EXPECT_FALSE(c) TPP_FW_CHECK(!(c))
#define EXPECT_EQ(a, b) TPP_FW_CHECK((a) == (b))
#define EXPECT_NE(a, b) TPP_FW_CHECK((a) != (b))
#define EXPECT_LT(a, b) TPP_FW_CHECK((a) < (b))
#define EXPECT_LE(a, b) TPP_FW_CHECK((a) <= (b))
#define EXPECT_GE(a, b) TPP_FW_CHECK((a) >= (b))
#define EXPECT_GT(a, b) TPP_FW_CHECK((a) > (b))
#define EXPECT_STREQ(a, b) TPP_FW_CHECK(std::strcmp((a), (b)) == 0)
#define ASSERT_TRUE(c) do { if (!(c)) { TPP_FW_CHECK(c); return; } } while (0)
#define ASSERT_EQ(a, b) do { if (!((a) == (b))) { TPP_FW_CHECK((a) == (b)); return; } } while (0)
#define TEST(suite, name) static void suite##_##name(); static tpp_fw_plain::Add suite##_##name##_add(suite##_##name); static void suite##_##name()
#else
#include <gtest/gtest.h>
#endif

#endif  // TPP_FW_TEST_CHECK_HPP_
