// parking_outline.cpp: COMPILE ONLY, no test. It shows that the API of Blink carries a second application: two distance parts, an alarm, a state message published
// only when a level changed or a heartbeat time passed, and one method that changes the interval. There is no proto yet: the messages, their codec, the topic and
// the method with its ids are STAND-IN, written by hand where a generator would write them (compare would-generate/blink.app.hpp).
#include <cstring>

#include "fw/app.hpp"
#include "fw/distance.hpp"
#include "link/drivers/memory/memory.hpp"

namespace parking {

// ---- STAND-IN: hand-written messages (no proto yet); the codec copies raw bytes, it is not protobuf ----
struct State { std::uint32_t level_a_mm = 0, level_b_mm = 0; };           ///< STAND-IN message: the two levels in millimetres.
struct SetIntervalRequest { std::uint32_t interval_ms = 0; };              ///< STAND-IN message: the new interval between two measurements.
struct SetIntervalReply { std::uint32_t interval_ms = 0; };                ///< STAND-IN message: the interval now in force.

/// STAND-IN codec: the bytes of a plain struct, as they are.
template <class T>
struct RawCodec {
  /// Copies v into out; BufferTooSmall when it does not fit.
  static tpp::link::Result<std::size_t> encode(const T& v, std::span<std::byte> out) {
    if (out.size() < sizeof v) return tpp::link::Status::BufferTooSmall;
    std::memcpy(out.data(), &v, sizeof v);
    return sizeof v;
  }
  /// Copies a T out of in; InvalidArgument when the size is wrong.
  static tpp::link::Result<T> decode(std::span<const std::byte> in) {
    T v{};
    if (in.size() != sizeof v) return tpp::link::Status::InvalidArgument;
    std::memcpy(&v, in.data(), sizeof v);
    return v;
  }
};

}  // namespace parking
/// STAND-IN codecs of the three messages.
template <> struct tpp::link::CodecFor<parking::State> : parking::RawCodec<parking::State> {};
template <> struct tpp::link::CodecFor<parking::SetIntervalRequest> : parking::RawCodec<parking::SetIntervalRequest> {};  ///< STAND-IN.
template <> struct tpp::link::CodecFor<parking::SetIntervalReply> : parking::RawCodec<parking::SetIntervalReply> {};      ///< STAND-IN.

namespace parking {

/// STAND-IN ids: the topic and the method that a generated service would give (id, channel).
inline constexpr tpp::link::Topic<State> kState{.id = 32, .channel = 1};
inline constexpr tpp::link::Method<SetIntervalRequest, SetIntervalReply> kSetInterval{.id = 33, .channel = 2};  ///< STAND-IN: see kState.

/// STAND-IN sensor: a Distance that answers a fixed number (a real part would read its chip through fw/hw.h).
class FixedDistance final : public tpp::fw::Distance {
 public:
  /// Nothing to put in a safe state.
  int32_t start() override { return 0; }
  /// The fixed distance.
  tpp::fw::Result<std::uint32_t> read_mm() override { return mm; }
  std::uint32_t mm = 1000;  ///< What read_mm answers.
};

/// STAND-IN for the generated base: the parts, the binding of the method, and publish of the state. The owner's class below never sees a Link type but Rpc.
template <class App>
class ParkingBase : public tpp::fw::AppBase<App> {
 public:
  FixedDistance level_a, level_b;  ///< The two parts that measure the levels.
  /// Joins the app to the link and the runner; serves SetInterval if the app has it.
  tpp::link::Status bind(tpp::link::Connection conn, tpp::fw::Runner& runner) {
    conn_ = conn;
    App* app = static_cast<App*>(this);
    tpp::link::Status st = tpp::link::Status();
    if constexpr (requires(App& a, const SetIntervalRequest& q, SetIntervalReply& p) { a.SetInterval(q, p); }) {
      st = conn->serve(kSetInterval, [app](const SetIntervalRequest& request, tpp::link::Reply<SetIntervalReply> reply) -> tpp::link::Status {
        SetIntervalReply out;
        const tpp::link::Rpc rc = app->SetInterval(request, out);
        const bool taken = rc == tpp::link::Rpc::Ok ? reply.ok(out).ok() : reply.fail(rc).ok();
        return taken ? tpp::link::Status(tpp::link::Status::Ok) : tpp::link::Status(tpp::link::Status::Busy);
      });
    }
    if (st) st = runner.add(level_a);
    if (st) st = runner.add(level_b);
    return st ? this->bind_runner(conn, runner) : st;
  }
  /// Publishes the state; true when the link took it (a refusal is not an error: the next measurement tries again).
  bool publish(const State& s, std::uint64_t now) { return conn_->publish(kState, s, now).ok(); }

 private:
  tpp::link::Connection conn_;  ///< The link, kept for publish.
};

/// THE OWNER'S CODE for the second application.
class ParkingApp : public ParkingBase<ParkingApp> {
 public:
  /// Called by the runner at start: measure every interval.
  void started() { arm(); }
  /// The one method: changes the interval and resets the alarm.
  tpp::link::Rpc SetInterval(const SetIntervalRequest& request, SetIntervalReply& reply) {
    if (request.interval_ms < kMinIntervalMs) return tpp::link::Rpc::InvalidArgument;
    interval_ms_ = request.interval_ms;
    (void)runner().cancel(alarm_);
    arm();
    reply.interval_ms = interval_ms_;
    return tpp::link::Rpc::Ok;
  }

 private:
  static constexpr std::uint32_t kMinIntervalMs = 100;      ///< The shortest interval the owner allows.
  static constexpr std::uint32_t kBucketMm = 50;            ///< A level changes when its distance moves to another bucket of this many millimetres.
  static constexpr std::uint64_t kHeartbeatMs = 60'000;     ///< The state is published at least this often.
  /// Sets the alarm that measures every interval.
  void arm() { alarm_ = runner().every(interval_ms_, [this](std::uint64_t now) { measure(now); }).value_or(0); }
  /// Measures both levels; publishes when one changed bucket or the heartbeat time passed.
  void measure(std::uint64_t now) {
    const auto a = level_a.read_mm(), b = level_b.read_mm();
    if (!a || !b) return;  // a failed measurement says nothing; the next alarm tries again
    const bool changed = a.value() / kBucketMm != last_.level_a_mm / kBucketMm || b.value() / kBucketMm != last_.level_b_mm / kBucketMm;
    if (!changed && published_ && now - last_at_ < kHeartbeatMs) return;
    const State now_state{a.value(), b.value()};
    if (publish(now_state, now)) last_ = now_state, last_at_ = now, published_ = true;
  }
  std::uint32_t interval_ms_ = 1000;  ///< The time between two measurements.
  tpp::fw::AlarmId alarm_ = 0;        ///< The alarm of started().
  State last_;                        ///< What was published last.
  std::uint64_t last_at_ = 0;         ///< When.
  bool published_ = false;            ///< Something was published already.
};

/// Makes the compiler build every function of the outline (nothing calls it).
int Outline(tpp::link::Connection conn, tpp::fw::Runner& runner);
int Outline(tpp::link::Connection conn, tpp::fw::Runner& runner) {
  static ParkingApp app;
  return app.bind(conn, runner).ok() ? 0 : 1;
}

}  // namespace parking
