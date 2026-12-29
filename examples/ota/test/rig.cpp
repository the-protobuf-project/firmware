// rig.cpp: see rig.hpp.
#include "rig.hpp"

#include <cstring>

#include "link.table.h"
#include "sign.h"

namespace ota_test {

ota_release Sign(const std::vector<std::uint8_t>& image, const Say& say) {
  ota_release r{};
  r.key_id = say.key_id;
  r.says.struct_size = sizeof r.says, r.says.abi_version = TPP_UPDATES_ABI_VERSION, r.says.layout = 1;
  r.says.digest_alg = TPP_UPDATES_DIGEST_SHA256, r.says.sig_alg = TPP_UPDATES_SIG_ECDSA_P256;
  r.says.image_size = static_cast<std::uint32_t>(image.size()), r.says.hw_mask = say.hw_mask;
  std::memcpy(r.says.product_id, say.product, 16);
  EXPECT_EQ(ota_image_version(image.data(), image.size(), &r.says.version), 0);
  EXPECT_EQ(ota_digest(image.data(), image.size(), r.says.image_digest), 0);
  EXPECT_EQ(tpp_updates_manifest_write(&r.says, r.body), TPP_UPDATES_OK);
  EXPECT_EQ(ota_sign(kTestKey, r.body, sizeof r.body, r.signature), 0);
  return r;
}

Rig::Rig()
    : board([](void* u, otalight::LinkStore& store) { return tpp::link::memory::Use(store, static_cast<Rig*>(u)->wire_.a(), otalight::LinkConfig()); },
            [](void* u) {  // a board that restarts says nothing: what its program left on the wire is lost
              tpp_link_transport_ops ops{};
              std::uint8_t unit[244];
              std::uint32_t n = 1;
              const auto end = static_cast<Rig*>(u)->wire_.b();
              if (tpp_host_pair_ops(end.pair, end.index, &ops) != TPP_LINK_OK) return;
              while (n != 0 && ops.receive(ops.user, unit, sizeof unit, &n) == TPP_LINK_OK) {}
            },
            this) {}

std::int32_t Rig::Step(void* user, std::uint64_t* now_ms) {
  auto* r = static_cast<Rig*>(user);
  std::uint64_t next = 0;
  r->board.Round(r->now);
  do {
    (void)tpp_link_conn_step(&r->conn_, r->now, &next);
  } while (tpp_link_hub_poll(&r->hub_, r->now) != 0);
  *now_ms = ++r->now;
  return r->cut_at != 0 && r->board.status().offset >= r->cut_at ? TPP_UPDATES_E_IO : TPP_UPDATES_OK;
}

bool Rig::HostAgain() {
  const tpp_updates_host_io io{sizeof io, TPP_UPDATES_ABI_VERSION, this, Step};
  tpp_link_config cfg{};
  cfg.struct_size = sizeof cfg, cfg.abi_version = TPP_LINK_ABI_VERSION, cfg.max_packet = cfg.mtu = 244;
  cfg.channels = LINK_TABLE_CHANNELS_NEEDED, cfg.max_message = LINK_TABLE_MAX_MESSAGE, cfg.rx_slots = cfg.tx_slots = cfg.max_calls = 4, cfg.stream_window = 2;
  hub_ = tpp_link_hub{}, conn_ = tpp_link_conn{}, cut_at = 0;
  const auto end = wire_.b();
  return tpp_updates_host_attach(&hub_, host_mem_, sizeof host_mem_, &host) == TPP_UPDATES_OK && tpp_link_hub_fill(&hub_, &cfg) == TPP_LINK_OK &&
         tpp_link_memory_use(&conn_, end.pair, end.index, nullptr, &cfg, link_mem_, sizeof link_mem_) == TPP_LINK_OK &&
         tpp_updates_host_use(host, tpp_link_conn_link(&conn_), &io) == TPP_UPDATES_OK;
}

bool Rig::Go(const std::vector<std::uint8_t>& image) { return board.Flash(image, now) && HostAgain() && RunOpen(); }

void Rig::RunFor(std::uint32_t ms) {
  const std::uint64_t end = now + ms;
  std::uint64_t t = 0;
  tpp_updates_status st{};
  while (now < end) {
    (void)Step(this, &t);
    if (now - tpp_updates_host_now(host) > 5000) (void)tpp_updates_host_inspect(host, 0, &st);  // the host takes the time only while it waits for an answer: keep its clock near
  }
}

bool Rig::RunOpen(std::uint32_t ms) {
  for (std::uint32_t i = 0; i < ms && tpp_link_get_state(tpp_link_conn_link(&conn_)) != TPP_LINK_STATE_OPEN; ++i) RunFor(1);
  return tpp_link_get_state(tpp_link_conn_link(&conn_)) == TPP_LINK_STATE_OPEN;
}

tpp_updates_attempt Rig::Send(const std::vector<std::uint8_t>& image, const ota_release& release, std::uint32_t in_trial, std::uint32_t id, std::uint32_t apply) {
  tpp_updates_run run{};
  tpp_updates_attempt rec{};
  run.struct_size = sizeof run, run.abi_version = TPP_UPDATES_ABI_VERSION, run.attempt_id = id;
  run.body = release.body, run.signature = release.signature, run.key_id = release.key_id, run.apply = apply, run.in_trial = in_trial;
  run.image = {static_cast<std::uint32_t>(image.size()), const_cast<std::uint8_t*>(image.data()),
               [](void* u, std::uint32_t at, std::uint8_t* buf, std::uint32_t n) -> std::int32_t { return std::memcpy(buf, static_cast<std::uint8_t*>(u) + at, n), TPP_UPDATES_OK; }};
  EXPECT_EQ(tpp_updates_host_run(host, &run, &rec), TPP_UPDATES_OK);
  return rec;
}

tpp_updates_status Rig::Ask() {
  tpp_updates_status st{};
  std::int32_t rc = -1;
  for (int i = 0; i < 40 && rc != 0; ++i) {  // the first calls after a restart end with the old session
    if (i != 0) RunFor(100);
    rc = RunOpen() ? tpp_updates_host_inspect(host, 0, &st) : -1;
  }
  EXPECT_EQ(rc, 0);
  return st;
}

}  // namespace ota_test
