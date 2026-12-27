// WRITTEN BY HAND in this sketch. A later generator would write it from blink.proto and firmware.yaml. It is the whole glue between the owner's App and Link:
// the parts (from the wiring of firmware.yaml), the sizes of the link, and the binding of each method of the Link-generated service to the member function of App.
#ifndef BLINK_V1_APP_HPP_
#define BLINK_V1_APP_HPP_

#include <cstring>

#include "blink/v1/blink.service.hpp"  // Link's output, role=device
#include "fw/app.hpp"

namespace blink::v1 {

inline constexpr std::uint32_t kLedPin = 2;      ///< From firmware.yaml: the pin of the part "led".
inline constexpr bool kLedSafeOn = false;        ///< From firmware.yaml: "safe: off", the level the runner gives the pin at start.
/// From firmware.yaml: which part is on which pin. The simulator takes its wiring from it.
inline constexpr tpp::fw::Wired kWiring[] = {{"led", kLedPin}};

/// How many requests the device serves at once (Limits::max_calls); the same number of places keep a reply that Link cannot send at once (Limits::parked).
inline constexpr std::uint32_t kServedAtOnce = 2;

/// The sizes of the link of the device, from the numbers that Link generated: its channels, handlers and largest message.
inline constexpr tpp::link::Limits kLimits{.max_packet = 244, .mtu = 244, .channels = blink_table::kChannelsNeeded, .max_message = blink_table::kMaxMessage,
                                           .rx_slots = 1, .tx_slots = 1, .max_calls = kServedAtOnce, .handlers = blink_table::kHandlersNeeded,
                                           .stream_window = 0, .parked = kServedAtOnce};
static_assert(blink_table::Fits(kLimits) && link::Blink::Fits(kLimits), "the limits must fit the table and the service");

/// The memory of the link of the device: no heap.
using Store = tpp::link::Storage<kLimits>;

/// What Link needs to know about this side: the names, the schema digest and the protobuf codec of the payloads.
inline tpp::link::Config LinkConfig() {
  return tpp::link::Config{.names = blink_table::kNames, .schema_digest = blink_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
}

/// The parts of Blink, as firmware.yaml wires them.
struct Parts {
  tpp::fw::Output led{kLedPin, kLedSafeOn};  ///< The LED on its pin, off at start.
};

/// The base of the owner's App: it has parts and binds each method of the service to App's member function of the same name.
template <class App>
class BlinkApp : public tpp::fw::AppBase<App> {
 public:
  Parts parts;  ///< The parts, for the owner's methods.

  /// Joins the app to the link of conn and to the runner: takes the service, serves both methods, adds the parts to the runner. Ok, or why not.
  tpp::link::Status bind(tpp::link::Connection conn, tpp::fw::Runner& runner) {
    const link::Blink service = link::Blink::Use(conn, link::Blink::Codecs{});
    if (!service.status()) return service.status();
    App* app = static_cast<App*>(this);
    tpp::link::Status st;
    // A method the App does not have is not served: the link answers it NoHandler, so an App with no method at all (app/blank.hpp) builds and runs.
    if constexpr (requires(App& a, const GetLedRequest& q, Led& l) { a.GetLed(q, l); }) {
      st = service.GetLed().Serve([app](const GetLedRequest& request, tpp::link::Reply<Led> reply) -> tpp::link::Status {
        Led led = blink_v1_Led_init_zero;
        return Answer(reply, IsLed(request.name) ? app->GetLed(request, led) : tpp::link::Rpc::InvalidArgument, led);
      });
    }
    if constexpr (requires(App& a, const SwitchLedRequest& q, Led& l) { a.SwitchLed(q, l); }) {
      if (st) st = service.SwitchLed().Serve([app](const SwitchLedRequest& request, tpp::link::Reply<Led> reply) -> tpp::link::Status {
        Led led = blink_v1_Led_init_zero;
        return Answer(reply, IsLed(request.name) ? app->SwitchLed(request, led) : tpp::link::Rpc::InvalidArgument, led);
      });
    }
    if (st) st = runner.add(parts.led);
    return st ? this->bind_runner(conn, runner) : st;
  }

 private:
  /// True when name is the one name of the singleton: "led".
  static bool IsLed(const char* name) { return std::strcmp(name, "led") == 0; }
  /// Sends the answer: the singleton name "led" is filled in for the owner, then reply.ok or reply.fail from rc.
  /// The method has already run when a reply is refused, so the base asks Link to keep the reply (Limits::parked), and Busy is returned only when every
  /// kept place is full. In that last case the host sends the request again and the method runs twice.
  static tpp::link::Status Answer(const tpp::link::Reply<Led>& reply, tpp::link::Rpc rc, Led& led) {
    std::memcpy(led.name, "led", 4);
    const bool taken = rc == tpp::link::Rpc::Ok ? reply.ok(led).ok() : reply.fail(rc).ok();
    return taken ? tpp::link::Status(tpp::link::Status::Ok) : tpp::link::Status(tpp::link::Status::Busy);
  }
};

}  // namespace blink::v1

#endif  // BLINK_V1_APP_HPP_
