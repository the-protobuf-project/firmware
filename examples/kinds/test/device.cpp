// device.cpp: the device of the test, made with Link itself: "kinds_device PORT" serves all four kinds of call on a serial port until it is killed. fw generates the device side
// of calls with one request and one reply only, so the streams are served by hand here.
#include <chrono>
#include <cstdio>
#include <cstring>
#include <optional>
#include <thread>

#include "kinds.codec.hpp"
#include "link/drivers/serial/serial.hpp"

namespace {
namespace v1 = kinds::v1;
using tpp::link::Incoming;
using tpp::link::Rpc;
using tpp::link::Status;
using tpp::link::Step;

/// The sizes of the link: four items may be on their way in a stream.
constexpr tpp::link::Limits kLimits{.max_packet = 244, .mtu = 244, .channels = kinds_table::kChannelsNeeded, .max_message = kinds_table::kMaxMessage, .rx_slots = 2, .tx_slots = 2,
                                    .max_calls = 2, .handlers = v1::link::Kinds::kHandlersNeeded, .stream = true, .stream_window = 4, .parked = 2};

/// What the calls remember.
struct State {
  std::optional<tpp::link::StreamReply<v1::CountUpResponse>> counting;  ///< The count that runs.
  std::uint32_t next = 1;                                               ///< The next number.
  std::uint32_t last = 0;                                               ///< The last one; 0: none.
  v1::AddUpResponse sum{};                                              ///< The sum so far.
};

/// Milliseconds on a clock that only goes forward.
std::uint64_t Now() { return static_cast<std::uint64_t>(std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now().time_since_epoch()).count()); }

/// Serves the four methods.
Status Serve(const v1::link::Kinds& service, State& state) {
  State* s = &state;
  Status st = service.status();
  if (st) st = service.Echo().Serve([](const v1::EchoRequest& q, tpp::link::Reply<v1::EchoResponse> reply) -> Status {
    v1::EchoResponse out = kinds_v1_EchoResponse_init_zero;
    out.has_all = q.has_all;
    out.all = q.all;
    return reply.ok(out);
  });
  if (st) st = service.CountUp().Serve([s](Incoming<v1::CountUpRequest>& in, tpp::link::StreamReply<v1::CountUpResponse> reply) -> Status {
    if (in.step == Step::Start) s->counting = reply, s->next = 1, s->last = in.value->last;
    if (in.step == Step::Ended) s->counting.reset(), std::fputs("count: the caller has enough\n", stderr);
    return Status::Ok;
  });
  if (st) st = service.AddUp().Serve([s](Incoming<v1::AddUpRequest>& in, tpp::link::Reply<v1::AddUpResponse> reply) -> Status {
    if (in.step == Step::Start) s->sum = {};
    if (in.step == Step::Item) s->sum.sum += in.value->number, ++s->sum.items;
    return in.step == Step::End ? reply.ok(s->sum) : Status(Status::Ok);
  });
  if (st) st = service.Double().Serve([](Incoming<v1::DoubleRequest>& in, tpp::link::StreamReply<v1::DoubleResponse> reply) -> Status {
    if (in.step == Step::Item) return reply.send({in.value->number * 2});
    return in.step == Step::End ? reply.finish() : Status(Status::Ok);
  });
  return st;
}
}  // namespace

/// Runs the device on the port named by argv[1].
int main(int argc, char** argv) {
  if (argc != 2) return 2;
  static tpp::link::Storage<kLimits> store;
  const tpp::link::Config config{.names = kinds_table::kNames, .schema_digest = kinds_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
  auto made = tpp::link::serial::Connect(store, argv[1], config);
  if (!made) return std::fputs("kinds_device: cannot open the port\n", stderr), 1;
  const tpp::link::Connection line = made.value();
  State state;
  const v1::link::Kinds service = v1::link::Kinds::Use(line, v1::link::Kinds::Codecs{});
  if (!Serve(service, state)) return std::fputs("kinds_device: cannot serve\n", stderr), 1;
  for (;;) {
    line.pump(Now());
    if (state.counting && (state.last == 0 || state.next <= state.last)) {
      if (state.counting->send({state.next}).ok()) ++state.next;
    } else if (state.counting && state.counting->finish().ok()) {
      state.counting.reset();
    }
    std::this_thread::sleep_for(std::chrono::milliseconds(1));
  }
}
