// Form A, device side. One handler, a switch on the enum. Bodies are bytes: packed and
// unpacked by hand with the codec that the link uses. Nothing checks body against command.
#pragma once
#include <cstring>

#include "commands/a/v1/device.service.hpp"
#include "shared.hpp"
#include "stubs.hpp"

#define A_(x) commands_a_v1_##x
namespace form_a {
using tpp::link::CodecFor;
using Req = A_(ExecuteCommandRequest);
using Rep = A_(ExecuteCommandResponse);

template <class M, class B>
bool unpack(const B& b, M& m) {
  auto r = CodecFor<M>::decode({reinterpret_cast<const std::byte*>(b.bytes), b.size});
  if (r) m = r.value();
  return r.ok();
}
template <class M, class B>
bool pack(const M& m, B& b) {
  auto r = CodecFor<M>::encode(m, {reinterpret_cast<std::byte*>(b.bytes), sizeof b.bytes});
  if (r) b.size = static_cast<pb_size_t>(r.value());
  return r.ok();
}

// In is Req or BatchStep, Out is Rep or BatchResult: the same fields, so one body of code.
template <class In, class Out>
void run(const In& in, Out& out) {
  constexpr bool kTop = std::is_same_v<In, Req>;
  out.command = in.command;
  out.outcome = A_(Outcome_OUTCOME_OK);
  const auto fail = [&](auto o) { out.outcome = o; };
  switch (static_cast<std::uint32_t>(in.command)) {
    case A_(Command_COMMAND_GET_INFO): {
      const auto i = stub::get_info();
      A_(GetInfoReply) r{};
      std::strncpy(r.model, i.model, sizeof r.model - 1);
      std::strncpy(r.firmware_version, i.firmware, sizeof r.firmware_version - 1);
      r.reset_reason = static_cast<A_(ResetReason)>(i.reset_reason);
      if (!pack(r, out.body)) fail(A_(Outcome_OUTCOME_FAILED));
      break;
    }
    case A_(Command_COMMAND_READ_PIN): {
      A_(ReadPinArgs) a{};
      bool high = false;
      if (!unpack(in.body, a) || !shared::pin_ok(a.pin)) return fail(A_(Outcome_OUTCOME_BAD_INPUT));
      if (!stub::read_pin(a.pin, high)) return fail(A_(Outcome_OUTCOME_FAILED));
      A_(ReadPinReply) r{high ? A_(Level_LEVEL_HIGH) : A_(Level_LEVEL_LOW)};
      if (!pack(r, out.body)) fail(A_(Outcome_OUTCOME_FAILED));
      break;
    }
    case A_(Command_COMMAND_WRITE_PIN): {
      A_(WritePinArgs) a{};
      if (!unpack(in.body, a) || !shared::pin_ok(a.pin) || a.level == A_(Level_LEVEL_UNSPECIFIED)) return fail(A_(Outcome_OUTCOME_BAD_INPUT));
      if (!stub::write_pin(a.pin, a.level == A_(Level_LEVEL_HIGH))) fail(A_(Outcome_OUTCOME_FAILED));
      break;
    }
    case A_(Command_COMMAND_RESTART): {
      A_(RestartArgs) a{};
      std::uint32_t ms = 0;
      if (!unpack(in.body, a) || !a.has_delay || !shared::delay_ms(a.delay.seconds, a.delay.nanos, ms)) return fail(A_(Outcome_OUTCOME_BAD_INPUT));
      stub::restart_in(ms);
      fail(A_(Outcome_OUTCOME_ACCEPTED));
      break;
    }
    case A_(Command_COMMAND_LIST_COMMANDS): {
      A_(ListCommandsReply) r{};
      for (std::uint32_t c = 1; c <= 6; ++c) r.known[r.known_count++] = static_cast<A_(Command)>(c);
      if (!pack(r, out.body)) fail(A_(Outcome_OUTCOME_FAILED));
      break;
    }
    case A_(Command_COMMAND_BATCH): {
      if constexpr (!kTop) return fail(A_(Outcome_OUTCOME_NOT_ALLOWED));
      if constexpr (kTop) {
        A_(BatchArgs) a{};
        A_(BatchReply) r{};
        if (!unpack(in.body, a)) return fail(A_(Outcome_OUTCOME_BAD_INPUT));
        for (; r.results_count < a.steps_count; ++r.results_count) run(a.steps[r.results_count], r.results[r.results_count]);
        if (!pack(r, out.body)) fail(A_(Outcome_OUTCOME_FAILED));
      }
      break;
    }
    default:
      fail(A_(Outcome_OUTCOME_UNKNOWN_COMMAND));  // the number is echoed in out.command
  }
}

inline void handle(const Req& q, Rep& p) { run(q, p); }

// The sizes of the two payloads. The inner messages travel inside body (288 bytes): the largest must fit.
TPP_NB_HOLDS_LINK(A_(ExecuteCommandRequest_size), commands::a::v1::link::kExecuteCommandRequestMaxSize);
TPP_NB_HOLDS_LINK(A_(ExecuteCommandResponse_size), commands::a::v1::link::kExecuteCommandResponseMaxSize);
static_assert(A_(BatchArgs_size) <= 288 && A_(BatchReply_size) <= 288, "a batch does not fit in a body");

// The only registration: one method.
inline tpp::link::Status serve(commands::a::v1::link::Device& svc) {
  return svc.ExecuteCommand().Serve([](const Req& q, tpp::link::Reply<Rep> reply) -> tpp::link::Status {
    Rep p{};
    handle(q, p);
    return reply.ok(p) ? tpp::link::Status::Ok : tpp::link::Status::Busy;
  });
}
}  // namespace form_a
