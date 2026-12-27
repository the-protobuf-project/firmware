// Worst-case reply test (README.md, "Sizes: Link's number and nanopb's"). It fills the largest reply of a form, encodes it
// with nanopb and compares the byte count with Link's bound. Compile with -DFORM=1|2|3 -DLINK_BOUND=n (Link's kMaxMessage
// of the form). -DBEFORE=1 builds form 2 against before-fix/. Argument 1, if given: a file for the largest valid reply.
#include <pb_encode.h>

#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>

#if FORM == 1
#include "commands/a/v1/device.nb.h"
#define N(x) commands_a_v1_##x
using Rep = N(ExecuteCommandResponse);
#define REP_SIZE N(ExecuteCommandResponse_size)
#elif FORM == 2
#include "commands/b/v1/device.nb.h"
#define N(x) commands_b_v1_##x
using Rep = N(ExecuteCommandResponse);
#define REP_SIZE N(ExecuteCommandResponse_size)
#else
#include "commands/c/v1/device.nb.h"
#define N(x) commands_c_v1_##x
using Rep = N(ExecuteBatchResponse);
#define REP_SIZE N(ExecuteBatchResponse_size)
#endif

// Valid: every value passes the buf.validate rules of the proto. Extreme: the struct can hold it, the rules do not allow it
// (an enum of -1 is 10 bytes on the wire, and so is a negative int32).
// KnownOnly: valid except that the numbers of a list are negative (BEFORE only).
enum Mode { Valid, Extreme, KnownOnly };
template <class E> static E en(Mode m, E ok) { return m != Extreme ? ok : static_cast<E>(-1); }
[[maybe_unused]] static void fill(char* s, std::size_t n, char c) { std::memset(s, c, n); s[n] = 0; }

template <class T> static std::size_t size_of(const T& m) {
  std::size_t n = 0;
  return pb_get_encoded_size(&n, nanopb::MessageDescriptor<T>::fields(), &m) ? n : 0;
}
// Encodes into exactly cap bytes with a canary after them. Returns the bytes written; ok false when the buffer was too small.
template <class T> static std::size_t encode(const T& m, std::size_t cap, bool& ok, bool& canary_ok, std::string* out = nullptr) {
  std::string buf(cap + 16, '\xa5');
  pb_ostream_t s = pb_ostream_from_buffer(reinterpret_cast<pb_byte_t*>(buf.data()), cap);
  ok = pb_encode(&s, nanopb::MessageDescriptor<T>::fields(), &m);
  canary_ok = buf.find_first_not_of('\xa5', cap) == std::string::npos;
  if (out) *out = buf.substr(0, s.bytes_written);
  return s.bytes_written;
}

#if FORM == 2
static void info(N(GetInfoReply) & r, Mode m) {
  fill(r.model, 32, 'm'); fill(r.firmware_version, 16, 'v');
  r.reset_reason = en(m, N(ResetReason_RESET_REASON_PANIC));
}
static void list(N(ListCommandsReply) & r, Mode m) {
#ifdef BEFORE
  r.known_count = 8;
  for (auto& k : r.known) k = m == Valid ? 15 : -1;  // 15 is the largest number the proto allows: 1 byte
#else
  (void)m;
  r.get_info = r.read_pin = r.write_pin = r.restart = r.list_commands = r.batch = true;
#endif
}
// kind: 0 no member, 1 get_info, 2 read_pin, 3 write_pin, 4 restart, 5 list_commands
static void result(N(BatchResult) & r, int kind, Mode m) {
  r = {};
  r.outcome = en(m, N(Outcome_OUTCOME_OK));
  switch (kind) {
    case 1: r.which_reply = N(BatchResult_get_info_tag); info(r.get_info, m); break;
    case 2: r.which_reply = N(BatchResult_read_pin_tag); r.read_pin.level = en(m, N(Level_LEVEL_HIGH)); break;
    case 3: r.which_reply = N(BatchResult_write_pin_tag); break;
    case 4: r.which_reply = N(BatchResult_restart_tag); break;
    case 5: r.which_reply = N(BatchResult_list_commands_tag); list(r.list_commands, m); break;
  }
}
// top: 0 no member .. 5 as the kinds above, 6 batch of four results of the kinds in k.
static Rep make(int top, const int* k, Mode m) {
  Rep p{};
  p.outcome = en(m, N(Outcome_OUTCOME_OK));
  switch (top) {
    case 1: p.which_reply = N(ExecuteCommandResponse_get_info_tag); info(p.get_info, m); break;
    case 2: p.which_reply = N(ExecuteCommandResponse_read_pin_tag); p.read_pin.level = en(m, N(Level_LEVEL_HIGH)); break;
    case 3: p.which_reply = N(ExecuteCommandResponse_write_pin_tag); break;
    case 4: p.which_reply = N(ExecuteCommandResponse_restart_tag); break;
    case 5: p.which_reply = N(ExecuteCommandResponse_list_commands_tag); list(p.list_commands, m); break;
    case 6:
      p.which_reply = N(ExecuteCommandResponse_batch_tag);
      p.batch.results_count = 4;
      for (int i = 0; i < 4; ++i) result(p.batch.results[i], k[i], m);
  }
  return p;
}
static constexpr int kTops = 7, kKinds = 6;
#elif FORM == 3
static void cinfo(N(Info) & r, Mode m) {
  fill(r.name, 16, 'n'); fill(r.model, 32, 'm'); fill(r.firmware_version, 16, 'v');
  r.reset_reason = en(m, N(ResetReason_RESET_REASON_PANIC));
}
static void result(N(BatchResult) & r, int kind, Mode m) {
  r = {};
  r.outcome = en(m, N(Outcome_OUTCOME_OK));
  switch (kind) {
    case 1: r.which_reply = N(BatchResult_get_info_tag); cinfo(r.get_info, m); break;
    case 2: r.which_reply = N(BatchResult_read_pin_tag); r.read_pin.level = en(m, N(Level_LEVEL_HIGH)); break;
    case 3: r.which_reply = N(BatchResult_write_pin_tag); break;
    case 4: r.which_reply = N(BatchResult_restart_tag); break;
    case 5:
      r.which_reply = N(BatchResult_get_capabilities_tag);
      fill(r.get_capabilities.name, 16, 'c');
      r.get_capabilities.known_count = 8;
      for (auto& c : r.get_capabilities.known) c = en(m, N(Command_COMMAND_EXECUTE_BATCH));
      break;
  }
}
static Rep make(int, const int* k, Mode m) {
  Rep p{};
  p.results_count = 4;
  for (int i = 0; i < 4; ++i) result(p.results[i], k[i], m);
  return p;
}
static constexpr int kTops = 1, kKinds = 6;
#else
static Rep make(int, const int*, Mode m) {  // body bytes are at most 288; command and outcome are enums
  Rep p{};
  p.command = en(m, N(Command_COMMAND_BATCH));
  p.outcome = en(m, N(Outcome_OUTCOME_FAILED));
  p.body.size = 288;
  std::memset(p.body.bytes, 0xff, 288);
  return p;
}
static constexpr int kTops = 1, kKinds = 1;
#endif

struct Best { std::size_t n = 0; int top = 0, k[4] = {0, 0, 0, 0}; };

// Tries every reply shape: each top member, and for a batch every one of the four results over every kind.
static Best search(Mode m) {
  Best b;
  const int combos = kKinds * kKinds * kKinds * kKinds;
  for (int top = 0; top < kTops; ++top)
    for (int c = 0; c < ((FORM == 2 && top != 6) || kKinds == 1 ? 1 : combos); ++c) {
      int k[4] = {c % kKinds, c / kKinds % kKinds, c / kKinds / kKinds % kKinds, c / kKinds / kKinds / kKinds};
      const std::size_t n = size_of(make(top, k, m));
      if (n > b.n) { b.n = n; b.top = top; std::memcpy(b.k, k, sizeof k); }
    }
  return b;
}

int main(int argc, char** argv) {
  const Best v = search(Valid), x = search(Extreme);
  std::printf("shapes tried: %d top members, up to %d batch combinations each\n", kTops, kKinds * kKinds * kKinds * kKinds);
  std::printf("largest valid reply (all rules hold): %zu bytes  [top=%d results=%d,%d,%d,%d]\n", v.n, v.top, v.k[0], v.k[1], v.k[2], v.k[3]);
  bool ok, can;
  std::string bytes;
  const std::size_t w = encode(make(v.top, v.k, Valid), LINK_BOUND, ok, can, &bytes);
  std::printf("  encoded into a buffer of Link's bound (%d): ok=%d written=%zu canary_intact=%d\n", LINK_BOUND, ok, w, can);
  if (argc > 1) { if (FILE* f = std::fopen(argv[1], "wb")) { std::fwrite(bytes.data(), 1, bytes.size(), f); std::fclose(f); } }
  std::printf("  one byte less: ");
  encode(make(v.top, v.k, Valid), LINK_BOUND - 1, ok, can);
  std::printf("ok=%d canary_intact=%d\n", ok, can);
  std::printf("largest the struct can hold (extreme values): %zu bytes  [top=%d results=%d,%d,%d,%d]\n", x.n, x.top, x.k[0], x.k[1], x.k[2], x.k[3]);
  const std::size_t xw = encode(make(x.top, x.k, Extreme), LINK_BOUND, ok, can);
  std::printf("  encoded into a buffer of Link's bound: ok=%d written=%zu canary_intact=%d\n", ok, xw, can);
#ifdef BEFORE
  const Best o = search(KnownOnly);
  std::printf("largest reply with only the rule of known broken (negative numbers): %zu bytes\n", o.n);
#endif
  std::printf("nanopb size macro of the reply: %zu\n", static_cast<std::size_t>(REP_SIZE));
  std::printf("Link's bound: %d\n", LINK_BOUND);
#if FORM == 3
  N(Capabilities) c{};  // a payload of its own, with a list: Link's bound is 28 (gen/c/link), nanopb's size is larger
  fill(c.name, 16, 'c');
  c.known_count = 8;
  for (auto& k : c.known) k = N(Command_COMMAND_EXECUTE_BATCH);
  std::printf("Capabilities alone, full: %zu bytes; nanopb size macro: %zu\n", size_of(c), static_cast<std::size_t>(N(Capabilities_size)));
#endif
}
