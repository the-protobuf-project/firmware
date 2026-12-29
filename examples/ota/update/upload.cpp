// upload.cpp: UploadImage. The first chunk names the attempt; a chunk is taken when the core has room, its credit goes back when it is written to the flash, and the
// answer to the end of the stream follows the last write. So a sender can never be further ahead than the chunks that the core can hold.
#include "service.hpp"

namespace ota {
namespace {
using tpp::link::Rpc;
using tpp::link::Status;
using tpp::link::Step;
namespace msg = tpp::updates::v1;
constexpr Rpc kAborted = static_cast<Rpc>(10);     // google.rpc.Code ABORTED
constexpr Rpc kOutOfRange = static_cast<Rpc>(11);  // OUT_OF_RANGE
}  // namespace

void Service::refuse_upload(const UploadReply& reply, Rpc code) {
  (void)reply.fail(code);
  up_call_ = up_attempt_ = 0, up_end_ = false;
}

bool Service::open_upload(std::uint32_t attempt, const UploadReply& reply) {
  tpp_updates_reply out{};
  const std::int32_t rc = tpp_updates_upload_open(core_, attempt, &out);
  if (rc != TPP_UPDATES_OK) {
    refuse_upload(reply, rc == TPP_UPDATES_E_WOULD_BLOCK ? Rpc::Unavailable : code_of(rc, attempt));
    return false;
  }
  if (out.decision == TPP_UPDATES_DECISION_REFUSED) {  // "not now" is an answer, not a fault
    msg::UploadImageResponse rep{};
    rep.attempt_id = static_cast<std::int32_t>(attempt), rep.stored_offset = out.offset;
    rep.state = static_cast<tpp_updates_v1_UpdateState>(out.state), rep.reason = static_cast<tpp_updates_v1_UpdateReason>(out.reason);
    rep.has_retry_delay = out.retry_after_s != 0, rep.retry_delay.seconds = out.retry_after_s;
    (void)reply.ok(rep);
    up_call_ = up_attempt_ = 0;
    return false;
  }
  up_attempt_ = attempt, up_next_ = out.offset;
  return true;
}

Status Service::item(tpp::link::Incoming<Item>& in, const UploadReply& reply) {
  const Item& it = *in.value;
  const auto attempt = static_cast<std::uint32_t>(it.attempt_id);
  if (in.call_id != up_call_) return Status::Ok;  // a chunk of a call that was answered already
  if (attempt == 0 || it.offset < 0 || it.offset > UINT32_MAX || it.data.size == 0) return refuse_upload(reply, Rpc::InvalidArgument), Status::Ok;
  if (up_attempt_ == 0 && !open_upload(attempt, reply)) return Status::Ok;
  if (attempt != up_attempt_) return refuse_upload(reply, Rpc::InvalidArgument), Status::Ok;
  const auto offset = static_cast<std::uint32_t>(it.offset);
  if (offset > up_next_) return refuse_upload(reply, kOutOfRange), Status::Ok;
  const std::uint32_t before = tpp_updates_credit(core_);
  const std::int32_t rc = tpp_updates_upload(core_, attempt, offset, it.data.bytes, it.data.size);
  if (rc == TPP_UPDATES_E_WOULD_BLOCK) return Status::Busy;  // not while the window of the link is within the chunks of the core
  if (rc != TPP_UPDATES_OK) {
    const bool failed = rc == TPP_UPDATES_E_BAD_STATE && status().state == TPP_UPDATES_STATE_FAILED;
    refuse_upload(reply, failed ? kAborted : code_of(rc, 0));
    return Status::Ok;
  }
  if (tpp_updates_credit(core_) < before) in.keep(), ++inflight_;  // its credit comes after the write; a chunk that the device had already is taken at once
  if (offset + it.data.size > up_next_) up_next_ = offset + it.data.size;
  touched_ = true;
  return Status::Ok;
}

Status Service::serve_upload() {
  return service_->UploadImage().Serve([this](tpp::link::Incoming<Item>& in, UploadReply reply) {
    switch (in.step) {
      case Step::Start:
        if (up_call_ != 0 && up_call_ != in.call_id) return (void)reply.fail(Rpc::FailedPrecondition), Status(Status::Ok);  // one at a time
        if (tpp_updates_credit(core_) < staging_) return (void)reply.fail(Rpc::Unavailable), Status(Status::Ok);  // chunks of the call before are still being written
        up_call_ = in.call_id, up_attempt_ = inflight_ = 0, up_end_ = false;
        return Status(Status::Ok);
      case Step::Item: return item(in, reply);
      case Step::End:
        if (in.call_id == up_call_) up_end_ = true, up_reply_ = reply, touched_ = true;
        return Status(Status::Ok);
      case Step::Ended:  // cancelled, too late, or the link was lost: what was staged is still written, and a new call may open
        if (in.call_id == up_call_) up_call_ = up_attempt_ = 0, up_end_ = false;
        return Status(Status::Ok);
      case Step::Failed:
      case Step::Ready: break;
    }
    return Status(Status::Ok);
  });
}

bool Service::upload_turn(std::uint64_t now) {
  const std::uint32_t waiting = staging_ - tpp_updates_credit(core_);
  bool any = false;
  if (waiting < inflight_) {
    const std::uint32_t written = inflight_ - waiting;
    inflight_ = waiting;
    if (up_call_ != 0 && conn_.open()) (void)conn_->consume(tpp::link::Side::Callee, up_call_, written, now), any = true;
  }
  if (!up_end_ || waiting != 0) return any;
  const tpp_updates_status st = status();
  msg::UploadImageResponse rep{};
  rep.attempt_id = static_cast<std::int32_t>(up_attempt_), rep.stored_offset = st.offset;
  rep.state = static_cast<tpp_updates_v1_UpdateState>(st.state), rep.reason = static_cast<tpp_updates_v1_UpdateReason>(st.reason);
  if (up_reply_.ok(rep) == Status(Status::WouldBlock)) return any;  // the next turn tries again
  up_call_ = up_attempt_ = 0, up_end_ = false;
  return true;
}

}  // namespace ota
