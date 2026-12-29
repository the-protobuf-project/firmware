// device.cpp: see device.hpp.
#include "device.hpp"

#include <cstring>

namespace ota {

std::int32_t Device::start(const Platform& platform, const Identity& identity, Works works, void* user) {
  works_ = works, user_ = user;
  hooks_ = tpp_updates_hooks{};
  hooks_.struct_size = sizeof hooks_, hooks_.abi_version = TPP_UPDATES_ABI_VERSION, hooks_.user = this;
  hooks_.precheck = [](void*, std::uint32_t* retry) -> std::int32_t { return *retry = 0, TPP_UPDATES_GATE_OK; };  // this device has nothing that an update must not cut
  hooks_.health = [](void* u) -> std::int32_t {
    const auto* self = static_cast<const Device*>(u);
    return self->works_ != nullptr && self->works_(self->user_) ? TPP_UPDATES_HEALTH_OK : TPP_UPDATES_HEALTH_NOT_YET;
  };
  hooks_.keep_awake = [](void*, int) {};      // it never sleeps
  hooks_.before_reboot = [](void*) {};        // the outputs go safe when the next program starts (Runner::boot)
  hooks_.on_record = [](void*, const std::uint8_t*) {};
  config_ = tpp_updates_config{};
  config_.struct_size = sizeof config_, config_.abi_version = TPP_UPDATES_ABI_VERSION;
  config_.boot = platform.boot, config_.slot = platform.slot, config_.store = platform.store, config_.crypto = platform.crypto, config_.clock = platform.clock;
  config_.hooks = &hooks_;
  std::memcpy(config_.product_id, identity.product, sizeof config_.product_id);
  config_.hw_rev = identity.hw_rev, config_.staging_count = kWindow, config_.max_chunk = kChunk;
  config_.confirm.mode = TPP_UPDATES_CONFIRM_HOST, config_.confirm.healthy_ms = 1000, config_.confirm.trial_timeout_ms = identity.trial_timeout_ms;
  tpp_updates* core = nullptr;
  std::int32_t rc = tpp_updates_init(memory_, sizeof memory_, &config_, &core);
  if (rc == TPP_UPDATES_OK) rc = tpp_updates_start(core);
  if (rc == TPP_UPDATES_OK) core_ = core;
  return rc;
}

tpp::link::Status Device::bind(tpp::link::Connection conn, tpp::fw::Runner& runner) {
  if (core_ == nullptr) return tpp::link::Status::BadState;
  const tpp::link::Status st = service_.bind(conn, core_);
  runner_ = &runner;
  runner.listen(*this);  // also when the service was refused: a trial must still end
  return st;
}

tpp_updates_status Device::status() const {
  tpp_updates_status st{};
  st.struct_size = sizeof st, st.abi_version = TPP_UPDATES_ABI_VERSION;
  if (core_ != nullptr) (void)tpp_updates_status_get(core_, &st);
  return st;
}

void Device::round(std::uint64_t now) {
  if (core_ == nullptr) return;
  soon_ = false;
  runner_->feed();  // a step can check the whole image
  next_ = tpp_updates_poll(core_);
  runner_->feed();
  if (service_.turn(now)) soon_ = true;
}

std::uint64_t Device::next() const {
  if (core_ == nullptr) return UINT64_MAX;
  if (soon_ || service_.touched()) return 0;
  return next_;
}

}  // namespace ota
