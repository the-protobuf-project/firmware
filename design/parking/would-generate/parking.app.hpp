// WRITTEN BY HAND in this sketch. A later generator would write it from parking.proto, device.proto and firmware.yaml. It is the whole glue between the owner's App
// and Link: the parts (the wiring), the sizes of the link, the settings, the binding of GetBay and ExecuteCommand to the application, and the topic ReportBay.
#ifndef PARKING_V1_APP_HPP_
#define PARKING_V1_APP_HPP_

#include <cstring>
#include <optional>
#include <type_traits>

#include "codecs.hpp"
#include "commands.hpp"
#include "fw/app.hpp"
#include "sim/distance.hpp"

namespace parking::v1 {

/// The name of the one bay (parking.proto: "It is always bay").
inline constexpr char kBayName[] = "bay";

/// How many requests the device serves at once (Limits::max_calls); the same number of places keep a reply that Link cannot send at once (Limits::parked).
inline constexpr std::uint32_t kServedAtOnce = 2;

/// The sizes of the link of the device, from the numbers that Link generated for the table of both services.
inline constexpr tpp::link::Limits kLimits{.max_packet = 244, .mtu = 244, .channels = link_table::kChannelsNeeded, .max_message = link_table::kMaxMessage,
                                           .rx_slots = 1, .tx_slots = 1, .max_calls = kServedAtOnce, .handlers = link_table::kHandlersNeeded,
                                           .stream_window = 0, .parked = kServedAtOnce};
static_assert(link_table::Fits(kLimits) && link::Parking::Fits(kLimits) && link_std::Device::Fits(kLimits), "the limits must fit the table and both services");

/// The memory of the link of the device: no heap.
using Store = tpp::link::Storage<kLimits>;

/// What Link needs to know about this side: the names, the schema digest and the protobuf codec of the payloads.
inline tpp::link::Config LinkConfig() {
  return tpp::link::Config{.names = link_table::kNames, .schema_digest = link_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
}

/// The part that firmware.yaml wires to both levels. Sketch only: the simulated part; a real build names the part of its chip here.
using DistancePart = tpp::fw::sim::ScriptedDistance;

/// The parts of the parking sensor, as firmware.yaml wires them.
struct Parts {
  DistancePart upper;  ///< The sensor of the upper level.
  DistancePart lower;  ///< The sensor of the lower level.
};

/// The base of the owner's App: it has the parts and the settings, serves GetBay by App::GetBay and ExecuteCommand by the glue of commands.hpp, and publishes ReportBay.
template <class App>
class ParkingApp : public tpp::fw::AppBase<App> {
 public:
  Parts parts;        ///< The parts, for the owner's code.
  Settings settings;  ///< The settings now: the owner reads them, the command setting_write changes them (App::settings_changed follows).

  /// Every setting starts at its default.
  ParkingApp() { kSettingTable.reset(settings); }

  /// Joins the app to the link of conn and to the runner: takes both services, serves GetBay and ExecuteCommand, adds the parts. Ok, or why not.
  tpp::link::Status bind(tpp::link::Connection conn, tpp::fw::Runner& runner) {
    App* app = static_cast<App*>(this);
    service_.emplace(link::Parking::Use(conn, link::Parking::Codecs{}));
    const link_std::Device standard = link_std::Device::Use(conn, link_std::Device::Codecs{});
    if (!service_->status()) return service_->status();
    if (!standard.status()) return standard.status();
    tpp::link::Status st = service_->GetBay().Serve([app](const GetBayRequest& request, tpp::link::Reply<Bay> reply) -> tpp::link::Status {
      app->runner().traffic();  // R21 d: a request keeps the session up
      Bay bay = parking_v1_Bay_init_zero;
      const bool ours = std::strcmp(request.name, kBayName) == 0;
      return Answer(reply, ours ? app->GetBay(request, bay) : tpp::link::Rpc::InvalidArgument, bay);
    });
    if (st) st = standard.ExecuteCommand().Serve([app](const commands::Request& request, tpp::link::Reply<commands::Response> reply) -> tpp::link::Status {
      app->runner().traffic();
      commands::Response response = tpp_firmware_v1_ExecuteCommandResponse_init_zero;
      commands::Execute(*app, request, response);
      return Answer(reply, tpp::link::Rpc::Ok, response);
    });
    // R20 a: an application with a member "kept" has it saved before a deep sleep and put back before started(). One without it (Blink) is not touched.
    if constexpr (requires(App& a) { a.kept; }) {
      using Kept = std::remove_cvref_t<decltype(std::declval<App&>().kept)>;
      static_assert(std::is_trivially_copyable_v<Kept>, "kept must be trivially copyable: it is saved as bytes (R20 a)");
      static_assert(sizeof(Kept) <= tpp::fw::kKeptMax, "kept must be at most 128 bytes (R20 a)");
      if (st) st = runner.keep(&app->kept, sizeof(Kept));
    }
    // R20 h: the decoded settings are saved with it and put back before started(); at power on they stay the defaults of the constructor (the store is not in this sketch).
    static_assert(std::is_trivially_copyable_v<Settings> && sizeof(Settings) <= tpp::fw::kSettingsMax, "the settings must fit the copy in the retained block (R20 h)");
    if (st) st = runner.keep_settings(&settings, sizeof(Settings));
    if (st) st = runner.add(parts.upper);
    if (st) st = runner.add(parts.lower);
    return st ? this->bind_runner(conn, runner) : st;
  }

  /// Publishes a report at the time of the runner's latest round. Best effort: WouldBlock or NotOpen is the status when it cannot go, and nothing is kept here: the application keeps
  /// what it owes (R21 c). A report that went keeps the session up a little longer (R21 d).
  tpp::link::Status ReportBay(const ReportBayRequest& report) {
    const tpp::link::Status st = service_->ReportBay().Send(report, this->runner().now());
    if (st.ok()) this->runner().traffic();
    return st;
  }

 private:
  /// Sends the answer: reply.ok, or reply.fail when rc is not Ok. The method has already run when a reply is refused, so the base asks Link to keep the reply
  /// (Limits::parked); Busy is returned only when every kept place is full, and then the host sends the request again and the method runs twice.
  template <class Rep>
  static tpp::link::Status Answer(const tpp::link::Reply<Rep>& reply, tpp::link::Rpc rc, const Rep& value) {
    const bool taken = rc == tpp::link::Rpc::Ok ? reply.ok(value).ok() : reply.fail(rc).ok();
    return taken ? tpp::link::Status(tpp::link::Status::Ok) : tpp::link::Status(tpp::link::Status::Busy);
  }
  std::optional<link::Parking> service_;  ///< The product service on the link; ReportBay publishes through it.
};

}  // namespace parking::v1

#endif  // PARKING_V1_APP_HPP_
