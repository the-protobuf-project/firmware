// calls.cpp: the six calls of the update service that have one answer. An attempt that a call names must be one that the device knows (NotFound otherwise).
#include <cstring>

#include "service.hpp"

namespace ota {
namespace {

using tpp::link::Reply;
using tpp::link::Rpc;
using tpp::link::Status;
namespace msg = tpp::updates::v1;

constexpr Rpc kNotFound = static_cast<Rpc>(5);   // google.rpc.Code NOT_FOUND
constexpr Rpc kDataLoss = static_cast<Rpc>(15);  // DATA_LOSS

/// Sends the answer: rep when code is Ok. Busy when the link has no room, so that the caller asks again: every call of the service may be repeated.
template <class Rep>
Status Answer(const Reply<Rep>& reply, Rpc code, const Rep& rep) {
  const Status sent = code == Rpc::Ok ? reply.ok(rep) : reply.fail(code);
  return sent ? sent : Status(Status::Busy);
}

/// The answer to a call that ends an attempt or keeps it: the state after it.
template <class Rep>
Status AnswerState(const Reply<Rep>& reply, Rpc code, std::uint32_t state) {
  Rep rep{};
  rep.state = static_cast<tpp_updates_v1_UpdateState>(state);
  return Answer(reply, code, rep);
}

}  // namespace

void ToMessage(tpp_updates_v1_Version& out, const tpp_updates_version& v) {
  out.major = v.major, out.minor = v.minor, out.revision = v.revision, out.build = v.build;
}

tpp_updates_record RecordOf(const tpp_updates_status& st) {
  tpp_updates_record r{};
  r.attempt_id = st.attempt_id, r.state = static_cast<std::uint8_t>(st.state), r.reason = static_cast<std::uint8_t>(st.reason);
  r.offset = st.offset, r.size = st.size, r.to_version = st.to_version, r.from_version = st.from_version;
  r.security_version = st.security_version, r.flags = static_cast<decltype(r.flags)>(st.reset_reason);
  std::memcpy(r.image_digest, st.image_digest, sizeof r.image_digest);
  return r;
}

void ToMessage(tpp_updates_v1_AttemptStatus& out, const tpp_updates_record& r) {
  out = tpp_updates_v1_AttemptStatus{};
  out.attempt_id = static_cast<std::int32_t>(r.attempt_id);
  out.state = static_cast<tpp_updates_v1_UpdateState>(r.state), out.reason = static_cast<tpp_updates_v1_UpdateReason>(r.reason);
  out.offset = r.offset, out.size = r.size, out.security_version = r.security_version;
  out.reset_reason = static_cast<std::int32_t>(r.flags & TPP_UPDATES_FLAG_RESET_MASK);
  out.has_previous_version = out.has_target_version = true;
  ToMessage(out.previous_version, r.from_version);
  ToMessage(out.target_version, r.to_version);
  out.image_digest.size = sizeof r.image_digest;
  std::memcpy(out.image_digest.bytes, r.image_digest, sizeof r.image_digest);
}

tpp_updates_status Service::status() const {
  tpp_updates_status st{};
  st.struct_size = sizeof st, st.abi_version = TPP_UPDATES_ABI_VERSION;
  (void)tpp_updates_status_get(core_, &st);
  return st;
}

bool Service::known(std::uint32_t attempt) const {
  if (status().attempt_id == attempt) return true;
  tpp_updates_record r{};
  for (std::uint32_t i = 0; tpp_updates_history_get(core_, i, &r) == TPP_UPDATES_OK; ++i) {
    if (r.attempt_id == attempt) return true;
  }
  return false;
}

Rpc Service::code_of(std::int32_t rc, std::uint32_t attempt) const {
  const bool state = rc == TPP_UPDATES_E_BAD_STATE, argument = rc == TPP_UPDATES_E_INVALID_ARGUMENT;
  if (rc == TPP_UPDATES_OK) return Rpc::Ok;
  if ((state || argument) && attempt != 0 && !known(attempt)) return kNotFound;
  if (state) return Rpc::FailedPrecondition;
  if (argument) return Rpc::InvalidArgument;
  if (rc == TPP_UPDATES_E_NOT_FOUND) return kNotFound;
  if (rc == TPP_UPDATES_E_IO || rc == TPP_UPDATES_E_CORRUPT) return kDataLoss;
  return rc == TPP_UPDATES_E_NO_SPACE ? Rpc::ResourceExhausted : Rpc::Internal;
}

Status Service::serve_calls() {
  const auto& service = *service_;
  Status st = service.status();
  if (st) st = service.InspectUpdateStatus().Serve([this](const msg::InspectUpdateStatusRequest& q, Reply<msg::InspectUpdateStatusResponse> reply) {
    const tpp_updates_status s = status();
    const auto asked = static_cast<std::uint32_t>(q.attempt_id);
    msg::InspectUpdateStatusResponse rep{};
    auto& d = rep.device;
    rep.has_device = d.has_running_version = true;
    d.product_id.size = sizeof s.product_id;
    std::memcpy(d.product_id.bytes, s.product_id, sizeof s.product_id);
    d.hw_rev = static_cast<std::int32_t>(s.hw_rev), d.security_floor = s.security_floor, d.running_confirmed = s.running_confirmed != 0;
    d.capabilities = static_cast<std::int32_t>(s.capabilities), d.max_chunk = static_cast<std::int32_t>(s.max_chunk);
    d.slot_capacity = s.slot_capacity, d.erase_size = s.erase_size;
    ToMessage(d.running_version, s.running);
    tpp_updates_record r = RecordOf(s);
    bool found = asked == 0 || asked == s.attempt_id;
    for (std::uint32_t i = 0; !found && tpp_updates_history_get(core_, i, &r) == TPP_UPDATES_OK; ++i) found = r.attempt_id == asked;
    rep.has_attempt = found && r.attempt_id != 0;
    if (rep.has_attempt) ToMessage(rep.attempt, r);
    return Answer(reply, found ? Rpc::Ok : kNotFound, rep);
  });
  if (st) st = service.OfferUpdate().Serve([this](const msg::OfferUpdateRequest& q, Reply<msg::OfferUpdateResponse> reply) {
    const auto& m = q.manifest;
    if (q.attempt_id == 0 || !q.has_manifest || m.key_id < 0) return Answer(reply, Rpc::InvalidArgument, msg::OfferUpdateResponse{});
    tpp_updates_reply out{};
    const std::int32_t rc = tpp_updates_offer(core_, static_cast<std::uint32_t>(q.attempt_id), m.body.bytes, m.body.size, static_cast<std::uint32_t>(m.key_id), m.signature.bytes,
                                              m.signature.size, static_cast<std::uint32_t>(q.preferred_chunk), &out);
    touched_ = true;
    msg::OfferUpdateResponse rep{};
    rep.decision = static_cast<tpp_updates_v1_Decision>(out.decision), rep.reason = static_cast<tpp_updates_v1_UpdateReason>(out.reason);
    rep.state = static_cast<tpp_updates_v1_UpdateState>(out.state), rep.offset = out.offset, rep.chunk_size = static_cast<std::int32_t>(out.chunk_size);
    rep.current_attempt_id = static_cast<std::int32_t>(out.current_attempt_id);
    rep.has_retry_delay = out.retry_after_s != 0, rep.retry_delay.seconds = out.retry_after_s;
    return Answer(reply, code_of(rc, 0), rep);
  });
  if (st) st = service.ApplyUpdate().Serve([this](const msg::ApplyUpdateRequest& q, Reply<msg::ApplyUpdateResponse> reply) {
    const auto id = static_cast<std::uint32_t>(q.attempt_id);
    const std::int64_t delay = q.has_reboot_delay ? q.reboot_delay.seconds * 1000 + q.reboot_delay.nanos / 1000000 : 0;
    if (q.has_reboot_delay && (q.reboot_delay.seconds < 0 || q.reboot_delay.seconds > 60 || q.reboot_delay.nanos < 0 || delay > 60000)) {
      return Answer(reply, Rpc::InvalidArgument, msg::ApplyUpdateResponse{});
    }
    tpp_updates_reply out{};
    const std::int32_t rc = tpp_updates_apply(core_, id, static_cast<std::uint32_t>(delay), &out);
    touched_ = true;
    msg::ApplyUpdateResponse rep{};
    rep.decision = static_cast<tpp_updates_v1_Decision>(out.decision), rep.reason = static_cast<tpp_updates_v1_UpdateReason>(out.reason);
    rep.state = static_cast<tpp_updates_v1_UpdateState>(out.state);
    return Answer(reply, code_of(rc, id), rep);
  });
  if (st) st = service.ConfirmUpdate().Serve([this](const msg::ConfirmUpdateRequest& q, Reply<msg::ConfirmUpdateResponse> reply) {
    const auto id = static_cast<std::uint32_t>(q.attempt_id);
    const Rpc code = code_of(tpp_updates_confirm_trial(core_, id), id);
    touched_ = true;
    return AnswerState(reply, code, status().state);
  });
  if (st) st = service.RevertUpdate().Serve([this](const msg::RevertUpdateRequest& q, Reply<msg::RevertUpdateResponse> reply) {
    const auto id = static_cast<std::uint32_t>(q.attempt_id);
    const Rpc code = code_of(tpp_updates_revert(core_, id), id);
    touched_ = true;
    return AnswerState(reply, code, status().state);
  });
  if (st) st = service.CancelUpdate().Serve([this](const msg::CancelUpdateRequest& q, Reply<msg::CancelUpdateResponse> reply) {
    const auto id = static_cast<std::uint32_t>(q.attempt_id);
    const Rpc code = code_of(tpp_updates_cancel(core_, id), id);
    touched_ = true;
    return AnswerState(reply, code, status().state);
  });
  return st;
}

}  // namespace ota
