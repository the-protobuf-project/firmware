// Form B, device side. One handler, a switch on the oneof. Every body has its type.
// A request with no member set (or a member this device does not know) is unknown.
#pragma once
#include <cstring>

#include "commands/b/v1/device.service.hpp"
#include "shared.hpp"
#include "stubs.hpp"

#define B_(x) commands_b_v1_##x
namespace form_b {
using Req = B_(ExecuteCommandRequest);
using Rep = B_(ExecuteCommandResponse);

// In is Req or BatchStep, Out is Rep or BatchResult: the same members, so one body of code.
template <class In, class Out>
void run(const In& in, Out& out) {
  constexpr bool kTop = std::is_same_v<In, Req>;
  out.outcome = B_(Outcome_OUTCOME_OK);
  const auto fail = [&](auto o) { out.outcome = o; };
  switch (in.which_command) {
    case B_(ExecuteCommandRequest_get_info_tag): {
      const auto i = stub::get_info();
      auto& r = out.get_info;
      out.which_reply = B_(ExecuteCommandResponse_get_info_tag);
      std::strncpy(r.model, i.model, sizeof r.model - 1);
      std::strncpy(r.firmware_version, i.firmware, sizeof r.firmware_version - 1);
      r.reset_reason = static_cast<B_(ResetReason)>(i.reset_reason);
      break;
    }
    case B_(ExecuteCommandRequest_read_pin_tag): {
      bool high = false;
      if (!shared::pin_ok(in.read_pin.pin)) return fail(B_(Outcome_OUTCOME_BAD_INPUT));
      if (!stub::read_pin(in.read_pin.pin, high)) return fail(B_(Outcome_OUTCOME_FAILED));
      out.which_reply = B_(ExecuteCommandResponse_read_pin_tag);
      out.read_pin.level = high ? B_(Level_LEVEL_HIGH) : B_(Level_LEVEL_LOW);
      break;
    }
    case B_(ExecuteCommandRequest_write_pin_tag): {
      const auto& a = in.write_pin;
      if (!shared::pin_ok(a.pin) || a.level == B_(Level_LEVEL_UNSPECIFIED)) return fail(B_(Outcome_OUTCOME_BAD_INPUT));
      if (!stub::write_pin(a.pin, a.level == B_(Level_LEVEL_HIGH))) return fail(B_(Outcome_OUTCOME_FAILED));
      out.which_reply = B_(ExecuteCommandResponse_write_pin_tag);
      break;
    }
    case B_(ExecuteCommandRequest_restart_tag): {
      std::uint32_t ms = 0;
      if (!in.restart.has_delay || !shared::delay_ms(in.restart.delay.seconds, in.restart.delay.nanos, ms)) return fail(B_(Outcome_OUTCOME_BAD_INPUT));
      stub::restart_in(ms);
      out.which_reply = B_(ExecuteCommandResponse_restart_tag);  // set and empty
      fail(B_(Outcome_OUTCOME_ACCEPTED));
      break;
    }
    case B_(ExecuteCommandRequest_list_commands_tag): {
      auto& r = out.list_commands;
      out.which_reply = B_(ExecuteCommandResponse_list_commands_tag);
      r.get_info = r.read_pin = r.write_pin = r.restart = r.list_commands = r.batch = true;
      break;
    }
    case B_(ExecuteCommandRequest_batch_tag): {  // only a Req has it: a BatchStep has no batch member
      if constexpr (kTop) {
        auto& r = out.batch;
        out.which_reply = B_(ExecuteCommandResponse_batch_tag);
        for (; r.results_count < in.batch.steps_count; ++r.results_count) run(in.batch.steps[r.results_count], r.results[r.results_count]);
      }
      break;
    }
    default:
      fail(B_(Outcome_OUTCOME_UNKNOWN_COMMAND));  // which_command is 0: the number is lost
  }
}

inline void handle(const Req& q, Rep& p) { run(q, p); }

// Both sizes are the same for this form (README.md); the build keeps the rule.
TPP_NB_HOLDS_LINK(B_(ExecuteCommandRequest_size), commands::b::v1::link::kExecuteCommandRequestMaxSize);
TPP_NB_HOLDS_LINK(B_(ExecuteCommandResponse_size), commands::b::v1::link::kExecuteCommandResponseMaxSize);

// The only registration: one method.
inline tpp::link::Status serve(commands::b::v1::link::Device& svc) {
  return svc.ExecuteCommand().Serve([](const Req& q, tpp::link::Reply<Rep> reply) -> tpp::link::Status {
    Rep p{};
    handle(q, p);
    return reply.ok(p) ? tpp::link::Status::Ok : tpp::link::Status::Busy;
  });
}
}  // namespace form_b
