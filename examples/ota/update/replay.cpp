// replay.cpp: the history of the attempts, newest first (ReplayUpdateAttempts), the two topics, and what binds the service to a link.
#include "service.hpp"

namespace ota {
namespace {
using tpp::link::Rpc;
using tpp::link::Status;
using tpp::link::Step;
namespace msg = tpp::updates::v1;
}  // namespace

void Service::replay_more() {
  Status sent;
  while (rp_at_ < rp_end_) {
    tpp_updates_record r{};
    if (tpp_updates_history_get(core_, rp_at_, &r) != TPP_UPDATES_OK) {  // fewer than asked for
      rp_end_ = rp_at_;
      break;
    }
    msg::ReplayUpdateAttemptsResponse item{};
    item.has_attempt = true;
    ToMessage(item.attempt, r);
    sent = rp_reply_.send(item);
    if (!sent) break;
    ++rp_at_;
  }
  if (sent) sent = rp_reply_.finish();
  if (sent == Status(Status::WouldBlock) || sent == Status(Status::Busy)) return;  // Step::Ready goes on
  if (!sent && !(sent == Status(Status::NotFound))) (void)rp_reply_.fail(Rpc::Internal);
  rp_active_ = false;
}

Status Service::serve_replay() {
  return service_->ReplayUpdateAttempts().Serve([this](tpp::link::Incoming<msg::ReplayUpdateAttemptsRequest>& in, Replay reply) {
    switch (in.step) {
      case Step::Start:
        if (in.value->max_count < 1 || in.value->max_count > 32) return (void)reply.fail(Rpc::InvalidArgument), Status(Status::Ok);
        if (rp_active_) return Status(Status::Busy);  // one at a time: the caller sends it again
        rp_reply_ = reply, rp_at_ = 0, rp_end_ = static_cast<std::uint32_t>(in.value->max_count), rp_active_ = true;
        replay_more();
        break;
      case Step::Failed:
        (void)reply.fail(in.status == Rpc::Ok ? Rpc::Internal : in.status);
        rp_active_ = false;
        break;
      case Step::Ended: rp_active_ = false; break;
      case Step::Ready:
        if (rp_active_) replay_more();
        break;
      case Step::Item:
      case Step::End: break;
    }
    return Status(Status::Ok);
  });
}

void Service::publish(std::uint64_t now) {
  if (!service_ || !conn_.open()) return;
  const tpp_updates_status st = status();
  const auto& service = *service_;
  const bool news = st.state != told_state_ || st.reason != told_reason_;
  owes_event_ = false;
  if (news && st.state >= TPP_UPDATES_STATE_READY && st.state != TPP_UPDATES_STATE_SWITCHING) {
    msg::PublishUpdateEventRequest event{};
    event.attempt_id = static_cast<std::int32_t>(st.attempt_id), event.has_running_version = true;
    event.state = static_cast<tpp_updates_v1_UpdateState>(st.state), event.reason = static_cast<tpp_updates_v1_UpdateReason>(st.reason);
    ToMessage(event.running_version, st.running);
    owes_event_ = service.PublishUpdateEvent().Send(event, now) == Status(Status::WouldBlock);
    if (owes_event_) return;  // the next turn tries again
  }
  told_state_ = st.state, told_reason_ = st.reason;
  const bool moving = st.state == TPP_UPDATES_STATE_DOWNLOADING || st.state == TPP_UPDATES_STATE_VERIFYING;
  if (!moving || st.offset == told_offset_ || now < told_at_ + 1000) return;
  msg::PublishUpdateProgressRequest progress{};
  progress.attempt_id = static_cast<std::int32_t>(st.attempt_id), progress.state = static_cast<tpp_updates_v1_UpdateState>(st.state);
  progress.offset = st.offset, progress.size = st.size;
  if (service.PublishUpdateProgress().Send(progress, now) == Status(Status::WouldBlock)) return;
  told_offset_ = st.offset, told_at_ = now;
}

Status Service::bind(tpp::link::Connection conn, tpp_updates* core) {
  conn_ = conn, core_ = core;
  const tpp_updates_status st = status();
  staging_ = st.staging_count, told_state_ = 0;
  service_.emplace(msg::link::Updates::Use(conn_, {}));
  Status ok = serve_calls();
  if (ok) ok = serve_upload();
  return ok ? serve_replay() : ok;
}

bool Service::turn(std::uint64_t now) {
  const bool any = upload_turn(now);
  publish(now);
  return any;
}

bool Service::touched() const {
  const bool was = touched_;
  touched_ = false;
  return was;
}

}  // namespace ota
