// Host test of the three dispatch files: builds the same requests, runs the handler, prints the bytes.
// It does not use the Link core: only handle()/do_*() and the nanopb codec. Compile with -DFORM=1|2|3.
#include <cstdio>
#include <cstring>
#include <algorithm>
#if FORM == 1
#include "a/dispatch.hpp"
#elif FORM == 2
#include "b/dispatch.hpp"
#else
#include "c/dispatch.hpp"
#endif

namespace stub {
Info get_info() { return {"TPP-DEVKIT-1", "1.2.3", 2}; }
bool read_pin(int pin, bool& high) { high = true; return pin != 40; }
bool write_pin(int pin, bool) { return pin != 40; }
void restart_in(std::uint32_t ms) { std::printf("  [stub restart_in %u ms]\n", ms); }
}  // namespace stub

template <class T>
static void dump(const char* tag, const T& m) {
  std::byte buf[512];
  auto r = tpp::link::CodecFor<T>::encode(m, buf);
  std::printf("%-26s %3zu B  ", tag, r ? r.value() : 0);
  if (r) for (std::size_t i = 0; i < r.value(); ++i) std::printf("%02x", static_cast<unsigned>(buf[i]));
  std::printf("%s\n", r ? "" : "ENCODE FAILED");
}

#if FORM == 1
using namespace form_a;
#define N(x) commands_a_v1_##x
static Req mk(int c) { Req q{}; q.command = static_cast<N(Command)>(c); return q; }
static N(BatchStep) step(int c) { N(BatchStep) s{}; s.command = static_cast<N(Command)>(c); return s; }
int main() {
  N(ReadPinArgs) rp{5}; N(WritePinArgs) wp{5, N(Level_LEVEL_HIGH)};
  Req q; Rep p;
  auto go = [&](const char* n, const Req& r) { p = {}; dump((std::string(n) + " req").c_str(), r); handle(r, p); dump((std::string(n) + " rep").c_str(), p); std::printf("  outcome=%d\n", (int)p.outcome); };
  q = mk(3); pack(wp, q.body); go("WritePin(5,high)", q);
  q = mk(2); pack(rp, q.body); go("ReadPin(5)", q);
  q = mk(1); go("GetInfo", q);
  q = mk(2); pack(wp, q.body); go("ReadPin(body=WritePinArgs)", q);
  q = mk(5); go("ListCommands", q);
  q = mk(99); go("Unknown(99)", q);
  q = mk(4); N(RestartArgs) ra{}; ra.has_delay = true; ra.delay.nanos = 250000000; pack(ra, q.body); go("Restart(250ms)", q);
  N(BatchArgs) ba{}; ba.steps_count = 3;
  ba.steps[0] = step(2); pack(rp, ba.steps[0].body); ba.steps[1] = step(3); pack(wp, ba.steps[1].body); ba.steps[2] = step(2); pack(rp, ba.steps[2].body);
  q = mk(6); pack(ba, q.body); go("Batch(R,W,R)", q);
  ba.steps[1] = step(6); q = mk(6); pack(ba, q.body); go("Batch(R,BATCH,R)", q);
  std::printf("sizeof Req=%zu Rep=%zu  max(Req)=%zu max(Rep)=%zu\n", sizeof(Req), sizeof(Rep), (size_t)N(ExecuteCommandRequest_size), (size_t)N(ExecuteCommandResponse_size));
#elif FORM == 2
using namespace form_b;
#define N(x) commands_b_v1_##x
int main() {
  Req q; Rep p;
  auto go = [&](const char* n, const Req& r) { p = {}; dump((std::string(n) + " req").c_str(), r); handle(r, p); dump((std::string(n) + " rep").c_str(), p); std::printf("  outcome=%d\n", (int)p.outcome); };
  q = {}; q.which_command = N(ExecuteCommandRequest_write_pin_tag); q.write_pin = {5, N(Level_LEVEL_HIGH)}; go("WritePin(5,high)", q);
  q = {}; q.which_command = N(ExecuteCommandRequest_read_pin_tag); q.read_pin.pin = 5; go("ReadPin(5)", q);
  q = {}; q.which_command = N(ExecuteCommandRequest_get_info_tag); go("GetInfo", q);
  q = {}; q.which_command = N(ExecuteCommandRequest_list_commands_tag); go("ListCommands", q);
  q = {}; go("Unknown(none set)", q);
  { const std::byte nb[] = {std::byte{0x3a}, std::byte{0x00}};  // field 7: a command of a newer host
    auto d = tpp::link::CodecFor<Req>::decode(nb);
    std::printf("decode field 7: ok=%d which_command=%d\n", (int)d.ok(), d.ok() ? (int)d.value().which_command : -1); }
  q = {}; q.which_command = N(ExecuteCommandRequest_restart_tag); q.restart.has_delay = true; q.restart.delay.nanos = 250000000; go("Restart(250ms)", q);
  q = {}; q.which_command = N(ExecuteCommandRequest_batch_tag); auto& b = q.batch; b.steps_count = 3;
  b.steps[0].which_command = N(BatchStep_read_pin_tag); b.steps[0].read_pin.pin = 5;
  b.steps[1].which_command = N(BatchStep_write_pin_tag); b.steps[1].write_pin = {5, N(Level_LEVEL_HIGH)};
  b.steps[2].which_command = N(BatchStep_read_pin_tag); b.steps[2].read_pin.pin = 5;
  go("Batch(R,W,R)", q);
  b.steps[1] = {}; go("Batch(R,none,R)", q);
  std::printf("sizeof Req=%zu Rep=%zu  max(Req)=%zu max(Rep)=%zu\n", sizeof(Req), sizeof(Rep), (size_t)N(ExecuteCommandRequest_size), (size_t)N(ExecuteCommandResponse_size));
#else
using namespace form_c;
#define N(x) commands_c_v1_##x
template <class Q, class P, O (*F)(const Q&, P&)>
static void call(const char* n, const Q& q) {
  P p{}; dump((std::string(n) + " req").c_str(), q); const O o = F(q, p); dump((std::string(n) + " rep").c_str(), p); std::printf("  outcome=%d\n", (int)o); }
int main() {
  N(ReadPinRequest) rp{5}; N(WritePinRequest) wp{5, N(Level_LEVEL_HIGH)};
  call<N(WritePinRequest), N(WritePinResponse), do_write_pin>("WritePin(5,high)", wp);
  call<N(ReadPinRequest), N(ReadPinResponse), do_read_pin>("ReadPin(5)", rp);
  N(GetInfoRequest) gi{}; std::strcpy(gi.name, "info"); call<N(GetInfoRequest), N(Info), do_info>("GetInfo", gi);
  N(GetCapabilitiesRequest) gc{}; std::strcpy(gc.name, "capabilities"); call<N(GetCapabilitiesRequest), N(Capabilities), do_capabilities>("GetCapabilities", gc);
  N(RestartRequest) rr{}; rr.has_delay = true; rr.delay.nanos = 250000000; call<N(RestartRequest), N(RestartResponse), do_restart>("Restart(250ms)", rr);
  N(ExecuteBatchRequest) q{}; q.steps_count = 3;
  q.steps[0].which_command = N(BatchStep_read_pin_tag); q.steps[0].read_pin = rp;
  q.steps[1].which_command = N(BatchStep_write_pin_tag); q.steps[1].write_pin = wp;
  q.steps[2].which_command = N(BatchStep_read_pin_tag); q.steps[2].read_pin = rp;
  N(ExecuteBatchResponse) p{}; dump("Batch(R,W,R) req", q); do_batch(q, p); dump("Batch(R,W,R) rep", p);
  q.steps[1] = {}; p = {}; dump("Batch(R,none,R) req", q); do_batch(q, p); dump("Batch(R,none,R) rep", p);
  std::printf("sizeof: GetInfoReq=%zu Info=%zu Batch req=%zu rep=%zu\n", sizeof(N(GetInfoRequest)), sizeof(N(Info)), sizeof(N(ExecuteBatchRequest)), sizeof(N(ExecuteBatchResponse)));
  std::printf("max sizeof request=%zu reply=%zu\n", std::max({sizeof(N(GetInfoRequest)), sizeof(N(ReadPinRequest)), sizeof(N(WritePinRequest)), sizeof(N(RestartRequest)), sizeof(N(GetCapabilitiesRequest)), sizeof(N(ExecuteBatchRequest))}),
              std::max({sizeof(N(Info)), sizeof(N(ReadPinResponse)), sizeof(N(Capabilities)), sizeof(N(ExecuteBatchResponse))}));
#endif
}
