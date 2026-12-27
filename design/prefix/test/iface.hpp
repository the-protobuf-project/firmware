// iface.hpp: what the test program sees of a world. No generated type is in it: every world (a device or a tool, one set of generated headers) is
// compiled in its own file, and the test program meets it only through these classes. Throwaway sketch.
#ifndef TPP_PREFIX_TEST_IFACE_HPP_
#define TPP_PREFIX_TEST_IFACE_HPP_

#include <cstdint>
#include <memory>
#include <vector>

#include "link/drivers/memory/memory.hpp"

namespace prefix {

/// The one size of every link here. Each world checks it against its own table with static_assert (Table::Fits).
inline constexpr tpp::link::Limits kLimits{.max_packet = 244, .mtu = 244, .channels = 3, .max_message = 64, .rx_slots = 1, .tx_slots = 1,
                                           .max_calls = 2, .handlers = 4, .stream_window = 0};
using Wire = tpp::link::memory::Wire<244>;  ///< The memory wire.

/// The members of the command oneof, as the tests name them. None: no member of the oneof is set in what the device decoded.
enum class Cmd : int { None = 0, Reboot = 1, SetLogLevel = 2, Identify = 3 };
/// The members of the event oneof. None: no member is set.
enum class Member : int { None = 0, Started = 1, BatteryLow = 2 };

/// What the link told the application, as it came (the Event of the link, in order).
struct Told {
  std::vector<tpp::link::Event> events;  ///< Every event, in order.
  /// True when an event with this code came.
  bool has(tpp::link::Ev code) const {
    for (const tpp::link::Event& e : events) if (e.code == code) return true;
    return false;
  }
  /// The argument of the first event with this code, or -1.
  std::int32_t arg(tpp::link::Ev code) const {
    for (const tpp::link::Event& e : events) if (e.code == code) return e.arg;
    return -1;
  }
};

/// What a side knows of its own name table (from its generated table unit).
struct TableInfo {
  std::uint32_t rows = 0;            ///< n: the entries of the table.
  std::uint32_t names_digest = 0;    ///< d(n).
  std::uint32_t schema_digest = 0;   ///< The digest of the payload schemas of the run.
  std::vector<std::uint32_t> prefix; ///< d(0)..d(n).
};

/// One end of a link: the connection and what its application was told. A world sets the table in start().
class Endpoint {
 public:
  virtual ~Endpoint() = default;
  /// Opens the link over end (which it takes over) and takes the services of the world; false when any of it failed.
  virtual bool start(tpp::link::memory::End end) = 0;
  /// Runs the link at time now; returns when to come back.
  std::uint64_t pump(std::uint64_t now) const { return conn_.pump(now); }
  /// Closes the link; the wire end goes with it.
  void close() { conn_.close(); }
  /// The session state.
  tpp::link::State state() const { return conn_->state(); }
  /// The agreed facts of the session (agreed_names, schemas_equal).
  tpp_link_peer_info peer() const {
    tpp_link_peer_info p{};
    (void)conn_->peer_info(p);
    return p;
  }
  /// The event counters of the link.
  tpp_link_counters counters() const {
    tpp_link_counters c{};
    (void)conn_->counters(c);
    return c;
  }
  /// Sends a PING (channel 0, control); done is set when it ends, with its status.
  tpp::link::Status ping(std::uint64_t now) {
    ping_done = false;
    return conn_->ping([this](tpp::link::Rpc r) { ping_done = true, ping_rpc = r; }, now);
  }
  Told told;                  ///< What the link told the application.
  TableInfo table;            ///< This side's own table.
  bool ping_done = false;     ///< The PING ended.
  tpp::link::Rpc ping_rpc = tpp::link::Rpc::Unavailable;  ///< How it ended.

 protected:
  /// Opens the link over end with the names of table and records what the link tells.
  bool open_link(tpp::link::memory::End end, const tpp::link::Config& config) {
    auto made = tpp::link::memory::Connect(store_, end, config);
    if (!made) return false;
    conn_ = made.value();
    conn_->on_event([this](const tpp::link::Event& e) { told.events.push_back(e); });
    return true;
  }
  tpp::link::Connection& conn() { return conn_; }  ///< The link, for a world.

 private:
  tpp::link::Storage<kLimits> store_;  ///< All the memory of the link.
  tpp::link::Connection conn_;         ///< The link.
};

/// What the last call of a tool ended with.
struct CallResult {
  bool done = false;                                      ///< The call ended.
  tpp::link::Rpc rpc = tpp::link::Rpc::Unavailable;       ///< How it ended.
  bool accepted = false;                                  ///< ExecuteCommand: the reply's accepted.
  std::uint32_t value = 0;                                ///< The reply's detail, millimetres or steps.
};
/// One DeviceEvent that arrived.
struct EventSeen {
  Member member = Member::None;      ///< Which member of the oneof was set.
  std::uint32_t value = 0;   ///< Its one number.
};

/// The host side: a tool (general only, newer, with its own row) or a product host. A call the world does not have answers NoHandler.
class Tool : public Endpoint {
 public:
  /// Calls ExecuteCommand with the member c (Identify only in the newer world), value in its one field.
  virtual tpp::link::Status execute(Cmd, std::uint32_t, std::uint64_t) { return tpp::link::Status::NoHandler; }
  /// Calls GetDistance of the product service.
  virtual tpp::link::Status get_distance(std::uint64_t) { return tpp::link::Status::NoHandler; }
  /// Calls SetThreshold of the product service.
  virtual tpp::link::Status set_threshold(std::uint32_t, std::uint64_t) { return tpp::link::Status::NoHandler; }
  /// Calls Calibrate of the service Other (only the diverged tool has it).
  virtual tpp::link::Status calibrate(std::uint32_t, std::uint64_t) { return tpp::link::Status::NoHandler; }
  CallResult last;                 ///< What the last call ended with.
  std::vector<EventSeen> events;   ///< The DeviceEvents that arrived.
};

/// The device side: general and product, as the product's firmware would serve them.
class Device : public Endpoint {
 public:
  /// Publishes DeviceEvent with the member m.
  virtual tpp::link::Status send_event(Member m, std::uint32_t value, std::uint64_t now) = 0;
  /// Publishes a DeviceEvent on a raw id (a row of the table that the peer may not have), to see what the link says.
  virtual tpp::link::Status send_on_id(std::uint32_t id, std::uint64_t now) = 0;
  std::vector<Cmd> commands;       ///< The member that each ExecuteCommand that reached the handler had after decoding.
  std::uint32_t product_calls = 0; ///< The product calls served.
};

std::unique_ptr<Device> MakeDevice();       ///< The device: general + product (4 rows).
std::unique_ptr<Tool> MakeToolGeneral();    ///< The tool of the general proto alone (2 rows).
std::unique_ptr<Tool> MakeToolNewer();      ///< The tool of the NEWER general proto alone (2 rows, one more oneof member).
std::unique_ptr<Tool> MakeToolDiverged();   ///< The tool of general + Other (3 rows: general rows, then its own).
std::unique_ptr<Tool> MakeToolProduct();    ///< The product host: general + product (4 rows).

}  // namespace prefix

#endif  // TPP_PREFIX_TEST_IFACE_HPP_
