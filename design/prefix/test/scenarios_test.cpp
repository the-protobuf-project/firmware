// scenarios_test.cpp: the four scenarios of the prefix rule (spec.md 9.3), each a named test. The device is always general + product (4 rows).
#include "rig.hpp"

using prefix::Cmd;
using prefix::Member;
using tpp::link::Ev;
using tpp::link::Rpc;
using tpp::link::Status;

namespace {
/// Runs the call that was just started until it ends.
bool Done(prefix::Rig& r) { return r.RunUntil([&r] { return r.tool->last.done; }); }
/// Publishes an event from the device. WouldBlock is a normal answer (the one transmit slot still waits for the ACK of the last reply): run the link and try again.
Status Publish(prefix::Rig& r, Member m, std::uint32_t value) {
  Status s = r.device->send_event(m, value, r.now);
  for (int i = 0; i < 100 && s == Status::WouldBlock; ++i) r.RunUntil([] { return false; }, 1), s = r.device->send_event(m, value, r.now);
  return s;
}
}  // namespace

// 1. The tool knows only the general service (2 rows); the device has general + product (4 rows), general rows first.
TEST(tool_with_prefix_table_works_and_both_sides_see_schemas_differ) {
  prefix::Rig r;
  CHECK(r.Start(prefix::MakeToolGeneral()));
  CHECK(r.RunOpen());
  prefix::ShowSide("tool", *r.tool);
  prefix::ShowSide("device", *r.device);
  CHECK_EQ(r.tool->table.rows, 2u);
  CHECK_EQ(r.device->table.rows, 4u);
  CHECK_EQ(r.tool->table.prefix[2], r.device->table.prefix[2]);  // the tool's whole table is the device's first two rows
  CHECK_EQ(r.tool->table.names_digest, r.device->table.prefix[2]);
  CHECK(r.tool->table.schema_digest != r.device->table.schema_digest);
  CHECK_EQ(r.tool->told.arg(Ev::Open), 2);                        // the agreed count is the tool's n
  CHECK_EQ(r.device->told.arg(Ev::Open), 2);                      // and it is 2 on the device, whose n is 4
  CHECK(!r.tool->told.has(Ev::NamesDiffer) && !r.device->told.has(Ev::NamesDiffer));
  CHECK(r.tool->told.has(Ev::SchemasDiffer) && r.device->told.has(Ev::SchemasDiffer));
  CHECK_EQ(r.tool->peer().schemas_equal, 0u);
  CHECK_EQ(r.device->peer().agreed_names, 2u);
  CHECK(r.device->table.rows > r.device->peer().agreed_names);    // the device can tell that its table is longer than the agreed one
  CHECK_EQ(r.tool->table.rows, r.tool->peer().agreed_names);      // the tool cannot: the count it is told is its own n
  // The call works, with both members the tool knows.
  CHECK(r.tool->execute(Cmd::Reboot, 1, r.now).ok());
  CHECK(Done(r));
  CHECK(r.tool->last.rpc == Rpc::Ok && r.tool->last.accepted && r.tool->last.value == 1);
  CHECK(r.tool->execute(Cmd::SetLogLevel, 3, r.now).ok());
  CHECK(Done(r));
  CHECK(r.tool->last.rpc == Rpc::Ok && r.tool->last.value == 3);
  CHECK(r.device->commands == (std::vector<Cmd>{Cmd::Reboot, Cmd::SetLogLevel}));
  // The topic arrives, both members.
  CHECK(Publish(r, Member::Started, 7).ok());
  CHECK(r.RunUntil([&r] { return r.tool->events.size() == 1; }));
  CHECK(Publish(r, Member::BatteryLow, 3300).ok());
  CHECK(r.RunUntil([&r] { return r.tool->events.size() == 2; }));
  CHECK(r.tool->events.size() == 2 && r.tool->events[0].member == Member::Started && r.tool->events[0].value == 7);
  CHECK(r.tool->events.size() == 2 && r.tool->events[1].member == Member::BatteryLow && r.tool->events[1].value == 3300);
  // A product row (id 34) is above the agreed count: the device refuses it locally and sends nothing.
  const std::uint32_t before = r.device->counters().packets_out;
  const Status s = r.device->send_on_id(34, r.now);
  SHOW("device sends on id 34 (a product row): %s; packets_out %u -> %u", s.name(), before, r.device->counters().packets_out);
  CHECK(s == Status::UnknownId);
  CHECK_EQ(r.device->counters().packets_out, before);
}

// 2. The tool is built from a NEWER general proto: one more member of the command oneof, no new row.
TEST(newer_tool_unknown_oneof_member_is_skipped_by_old_device) {
  prefix::Rig r;
  CHECK(r.Start(prefix::MakeToolNewer()));
  CHECK(r.RunOpen());
  prefix::ShowSide("tool", *r.tool);
  prefix::ShowSide("device", *r.device);
  CHECK_EQ(r.tool->table.names_digest, r.device->table.prefix[2]);  // no new row: the same two names
  CHECK_EQ(r.tool->told.arg(Ev::Open), 2);
  CHECK(!r.tool->told.has(Ev::NamesDiffer) && !r.device->told.has(Ev::NamesDiffer));
  CHECK(r.tool->told.has(Ev::SchemasDiffer) && r.device->told.has(Ev::SchemasDiffer));
  CHECK(r.tool->execute(Cmd::Reboot, 0, r.now).ok());            // a known member still works
  CHECK(Done(r));
  CHECK(r.tool->last.rpc == Rpc::Ok && r.tool->last.accepted);
  CHECK(r.tool->execute(Cmd::Identify, 5, r.now).ok());          // the new member: Link carries it
  CHECK(Done(r));
  const tpp_link_counters c = r.device->counters();
  SHOW("tool sent Identify(5); the device's handler ran %zu times and saw members {Reboot, %s}", r.device->commands.size(),
       r.device->commands.size() == 2 && r.device->commands[1] == Cmd::None ? "none set" : "other");
  SHOW("tool's call ended: %s (the device's own choice of answer for 'no member set')", r.tool->last.rpc == Rpc::Unimplemented ? "Unimplemented" : "other");
  SHOW("device counters: refused_unknown_id %u, refused_malformed %u, refused_no_handler %u, handler_bad_result %u", c.refused_unknown_id, c.refused_malformed,
       c.refused_no_handler, c.handler_bad_result);
  CHECK(r.device->commands == (std::vector<Cmd>{Cmd::Reboot, Cmd::None}));
  CHECK(r.tool->last.rpc == Rpc::Unimplemented);
  CHECK(c.refused_unknown_id == 0 && c.refused_malformed == 0 && c.refused_no_handler == 0 && c.handler_bad_result == 0);
  CHECK(Publish(r, Member::BatteryLow, 2900).ok());  // the topic still arrives
  CHECK(r.RunUntil([&r] { return r.tool->events.size() == 1; }));
  CHECK(r.tool->events.size() == 1 && r.tool->events[0].member == Member::BatteryLow && r.tool->events[0].value == 2900);
}

// 3. The tool's table is general + its own other row; the device's is general + product: they differ at row 3.
TEST(diverged_tables_disable_every_id_on_both_sides) {
  prefix::Rig r;
  CHECK(r.Start(prefix::MakeToolDiverged()));
  CHECK(r.RunOpen());
  prefix::ShowSide("tool", *r.tool);
  prefix::ShowSide("device", *r.device);
  CHECK_EQ(r.tool->table.rows, 3u);
  CHECK_EQ(r.tool->table.prefix[2], r.device->table.prefix[2]);  // rows 1 and 2 are the same ...
  CHECK(r.tool->table.prefix[3] != r.device->table.prefix[3]);   // ... row 3 is not
  CHECK(r.tool->told.has(Ev::NamesDiffer) && r.device->told.has(Ev::NamesDiffer));
  CHECK_EQ(r.tool->peer().agreed_names, 0u);
  CHECK_EQ(r.device->peer().agreed_names, 0u);
  CHECK(r.tool->state() == tpp::link::State::Open && r.device->state() == tpp::link::State::Open);  // the session is open, control works:
  CHECK(r.tool->ping(r.now).ok());
  CHECK(r.RunUntil([&r] { return r.tool->ping_done; }));
  CHECK(r.tool->ping_rpc == Rpc::Ok);
  const std::uint32_t t0 = r.tool->counters().packets_out, d0 = r.device->counters().packets_out;
  const Status general = r.tool->execute(Cmd::Reboot, 1, r.now);                // a general row, which the old general tool also has
  const Status other = r.tool->calibrate(1, r.now);                              // the tool's own row
  const Status event = r.device->send_event(Member::Started, 1, r.now);          // the device's topic
  const Status product = r.device->send_on_id(34, r.now);                        // the device's product row
  SHOW("tool: ExecuteCommand (id 33) %s, Calibrate (id 34) %s; device: DeviceEvent (id 32) %s, id 34 %s", general.name(), other.name(), event.name(), product.name());
  CHECK(general == Status::UnknownId && other == Status::UnknownId && event == Status::UnknownId && product == Status::UnknownId);
  CHECK(r.tool->counters().packets_out == t0 && r.device->counters().packets_out == d0);  // nothing was sent
  CHECK(r.device->commands.empty() && r.tool->events.empty());
}

// 4. A product host with the full table (4 rows) works with the device, and nothing differs.
TEST(product_host_with_full_table_works) {
  prefix::Rig r;
  CHECK(r.Start(prefix::MakeToolProduct()));
  CHECK(r.RunOpen());
  prefix::ShowSide("host", *r.tool);
  prefix::ShowSide("device", *r.device);
  CHECK_EQ(r.tool->table.rows, 4u);
  CHECK_EQ(r.tool->table.names_digest, r.device->table.names_digest);
  CHECK_EQ(r.tool->table.schema_digest, r.device->table.schema_digest);
  CHECK_EQ(r.tool->told.arg(Ev::Open), 4);
  CHECK_EQ(r.device->told.arg(Ev::Open), 4);
  CHECK(!r.tool->told.has(Ev::NamesDiffer) && !r.tool->told.has(Ev::SchemasDiffer));
  CHECK(!r.device->told.has(Ev::NamesDiffer) && !r.device->told.has(Ev::SchemasDiffer));
  CHECK_EQ(r.tool->peer().schemas_equal, 1u);
  CHECK(r.tool->execute(Cmd::Reboot, 1, r.now).ok());
  CHECK(Done(r));
  CHECK(r.tool->last.rpc == Rpc::Ok && r.tool->last.accepted);
  CHECK(r.tool->get_distance(r.now).ok());
  CHECK(Done(r));
  CHECK(r.tool->last.rpc == Rpc::Ok && r.tool->last.value == 420);
  CHECK(r.tool->set_threshold(300, r.now).ok());
  CHECK(Done(r));
  CHECK(r.tool->last.rpc == Rpc::Ok && r.tool->last.value == 300);
  CHECK(Publish(r, Member::Started, 9).ok());
  CHECK(r.RunUntil([&r] { return r.tool->events.size() == 1; }));
  CHECK_EQ(r.device->product_calls, 2u);
}
