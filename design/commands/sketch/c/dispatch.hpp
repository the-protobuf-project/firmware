// Form C, device side. One function for each command, typed in and out. Six registrations.
// The batch calls the same six functions. An unknown method never reaches this code.
#pragma once
#include <cstring>
#include <initializer_list>

#include "commands/c/v1/device.service.hpp"
#include "shared.hpp"
#include "stubs.hpp"

#define C_(x) commands_c_v1_##x
namespace form_c {
using tpp::link::Reply;
using tpp::link::Rpc;
using tpp::link::Status;
using namespace commands::c::v1;
using O = C_(Outcome);

inline O do_info(const GetInfoRequest& q, Info& r) {
  if (std::strcmp(q.name, "info") != 0) return C_(Outcome_OUTCOME_BAD_INPUT);
  const auto i = stub::get_info();
  std::strcpy(r.name, "info");
  std::strncpy(r.model, i.model, sizeof r.model - 1);
  std::strncpy(r.firmware_version, i.firmware, sizeof r.firmware_version - 1);
  r.reset_reason = static_cast<C_(ResetReason)>(i.reset_reason);
  return C_(Outcome_OUTCOME_OK);
}
inline O do_read_pin(const ReadPinRequest& q, ReadPinResponse& r) {
  bool high = false;
  if (!shared::pin_ok(q.pin)) return C_(Outcome_OUTCOME_BAD_INPUT);
  if (!stub::read_pin(q.pin, high)) return C_(Outcome_OUTCOME_FAILED);
  r.level = high ? C_(Level_LEVEL_HIGH) : C_(Level_LEVEL_LOW);
  return C_(Outcome_OUTCOME_OK);
}
inline O do_write_pin(const WritePinRequest& q, WritePinResponse&) {
  if (!shared::pin_ok(q.pin) || q.level == C_(Level_LEVEL_UNSPECIFIED)) return C_(Outcome_OUTCOME_BAD_INPUT);
  return stub::write_pin(q.pin, q.level == C_(Level_LEVEL_HIGH)) ? C_(Outcome_OUTCOME_OK) : C_(Outcome_OUTCOME_FAILED);
}
inline O do_restart(const RestartRequest& q, RestartResponse&) {
  std::uint32_t ms = 0;
  if (!q.has_delay || !shared::delay_ms(q.delay.seconds, q.delay.nanos, ms)) return C_(Outcome_OUTCOME_BAD_INPUT);
  stub::restart_in(ms);
  return C_(Outcome_OUTCOME_ACCEPTED);
}
inline O do_capabilities(const GetCapabilitiesRequest& q, Capabilities& r) {
  if (std::strcmp(q.name, "capabilities") != 0) return C_(Outcome_OUTCOME_BAD_INPUT);
  std::strcpy(r.name, "capabilities");
  for (std::uint32_t c = 1; c <= 6; ++c) r.known[r.known_count++] = static_cast<C_(Command)>(c);
  return C_(Outcome_OUTCOME_OK);
}

// In a batch: the step member that is set picks the function; none set is unknown.
inline void do_step(const C_(BatchStep) & s, C_(BatchResult) & r) {
  switch (s.which_command) {
    case C_(BatchStep_get_info_tag): r.which_reply = C_(BatchResult_get_info_tag); r.outcome = do_info(s.get_info, r.get_info); break;
    case C_(BatchStep_read_pin_tag): r.which_reply = C_(BatchResult_read_pin_tag); r.outcome = do_read_pin(s.read_pin, r.read_pin); break;
    case C_(BatchStep_write_pin_tag): r.which_reply = C_(BatchResult_write_pin_tag); r.outcome = do_write_pin(s.write_pin, r.write_pin); break;
    case C_(BatchStep_restart_tag): r.which_reply = C_(BatchResult_restart_tag); r.outcome = do_restart(s.restart, r.restart); break;
    case C_(BatchStep_get_capabilities_tag): r.which_reply = C_(BatchResult_get_capabilities_tag); r.outcome = do_capabilities(s.get_capabilities, r.get_capabilities); break;
    default: r.outcome = C_(Outcome_OUTCOME_UNKNOWN_COMMAND);
  }
}
inline void do_batch(const ExecuteBatchRequest& q, ExecuteBatchResponse& p) {
  for (; p.results_count < q.steps_count; ++p.results_count) do_step(q.steps[p.results_count], p.results[p.results_count]);
}

// A single method: run the function, answer, or fail with the status that fits.
template <class Q, class P, O (*F)(const Q&, P&)>
constexpr auto one() {
  return [](const Q& q, Reply<P> reply) -> Status {
    P p{};
    const O o = F(q, p);
    if (o == C_(Outcome_OUTCOME_OK) || o == C_(Outcome_OUTCOME_ACCEPTED)) return reply.ok(p) ? Status::Ok : Status::Busy;
    return reply.fail(o == C_(Outcome_OUTCOME_BAD_INPUT) ? Rpc::InvalidArgument : Rpc::Internal) ? Status::Ok : Status::Busy;
  };
}
constexpr auto batch() {
  return [](const ExecuteBatchRequest& q, Reply<ExecuteBatchResponse> reply) -> Status {
    ExecuteBatchResponse p{};
    do_batch(q, p);
    return reply.ok(p) ? Status::Ok : Status::Busy;
  };
}

inline Status first(std::initializer_list<Status> l) {
  for (const Status s : l) if (!s) return s;
  return Status::Ok;
}
// Build rule: nanopb's struct holds every message of the proto (equal for most, larger where a range or a packed list is in the proto).
TPP_NB_HOLDS_LINK(C_(GetInfoRequest_size), commands::c::v1::link::kGetInfoRequestMaxSize);
TPP_NB_HOLDS_LINK(C_(Info_size), commands::c::v1::link::kInfoMaxSize);
TPP_NB_HOLDS_LINK(C_(ReadPinRequest_size), commands::c::v1::link::kReadPinRequestMaxSize);
TPP_NB_HOLDS_LINK(C_(ReadPinResponse_size), commands::c::v1::link::kReadPinResponseMaxSize);
TPP_NB_HOLDS_LINK(C_(WritePinRequest_size), commands::c::v1::link::kWritePinRequestMaxSize);
TPP_NB_HOLDS_LINK(C_(WritePinResponse_size), commands::c::v1::link::kWritePinResponseMaxSize);
TPP_NB_HOLDS_LINK(C_(RestartRequest_size), commands::c::v1::link::kRestartRequestMaxSize);
TPP_NB_HOLDS_LINK(C_(RestartResponse_size), commands::c::v1::link::kRestartResponseMaxSize);
TPP_NB_HOLDS_LINK(C_(GetCapabilitiesRequest_size), commands::c::v1::link::kGetCapabilitiesRequestMaxSize);
TPP_NB_HOLDS_LINK(C_(Capabilities_size), commands::c::v1::link::kCapabilitiesMaxSize);
TPP_NB_HOLDS_LINK(C_(ExecuteBatchRequest_size), commands::c::v1::link::kExecuteBatchRequestMaxSize);
TPP_NB_HOLDS_LINK(C_(ExecuteBatchResponse_size), commands::c::v1::link::kExecuteBatchResponseMaxSize);

// Six registrations.
inline Status serve(commands::c::v1::link::Device& d) {
  return first({d.GetInfo().Serve(one<GetInfoRequest, Info, do_info>()),
                d.ReadPin().Serve(one<ReadPinRequest, ReadPinResponse, do_read_pin>()),
                d.WritePin().Serve(one<WritePinRequest, WritePinResponse, do_write_pin>()),
                d.Restart().Serve(one<RestartRequest, RestartResponse, do_restart>()),
                d.GetCapabilities().Serve(one<GetCapabilitiesRequest, Capabilities, do_capabilities>()),
                d.ExecuteBatch().Serve(batch())});
}
}  // namespace form_c
