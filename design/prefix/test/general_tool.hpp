// general_tool.hpp: the host side of the general service, written once. A world gives it its Traits (its generated service, table and message types);
// the Traits are in an anonymous namespace of the world's file, so no two worlds share a type here. Throwaway sketch.
#ifndef TPP_PREFIX_TEST_GENERAL_TOOL_HPP_
#define TPP_PREFIX_TEST_GENERAL_TOOL_HPP_

#include <optional>
#include <utility>

#include "iface.hpp"

namespace prefix {

/// A tool of the general service: calls ExecuteCommand, takes DeviceEvent. Tr: Svc (generated General, role=host), Req, Rep, EvReq, kNames, kSchema, table(),
/// fill(Req&, Cmd, value) and see(EvReq).
template <class Tr>
class GeneralTool : public Tool {
 public:
  bool start(tpp::link::memory::End end) override {
    table = Tr::table();
    const tpp::link::Config config{.names = Tr::kNames, .schema_digest = Tr::kSchema, .codecs = {tpp::link::Codec::Protobuf}};
    if (!open_link(end, config)) return false;
    general_.emplace(Tr::Svc::Use(conn(), typename Tr::Svc::Codecs{}));
    if (!general_->status().ok()) return false;
    return general_->DeviceEvent().Subscribe([this](const typename Tr::EvReq& e) { events.push_back(Tr::see(e)); }).ok();
  }
  tpp::link::Status execute(Cmd c, std::uint32_t value, std::uint64_t now) override {
    typename Tr::Req req{};
    if (!Tr::fill(req, c, value)) return tpp::link::Status::InvalidArgument;
    last = CallResult{};
    auto r = general_->ExecuteCommand().Call(req, [this](const tpp::link::Outcome<typename Tr::Rep>& o) {
      last.done = true, last.rpc = o.status, last.accepted = o.value.accepted, last.value = o.value.detail;
    }, now);
    if (r) call_ = std::move(r.value());
    return r.status();
  }

 protected:
  tpp::link::Call call_;  ///< The call in flight; dropping it would cancel it.

 private:
  std::optional<typename Tr::Svc> general_;  ///< The general service on the link.
};

}  // namespace prefix

/// A type that holds the numbers of the generated table unit in namespace ns (a namespace cannot be a template argument).
#define PREFIX_TABLE(Name, ns)                                                                                            \
  struct Name {                                                                                                           \
    static constexpr tpp::link::Names kNames = ns::kNames;                                                                \
    static constexpr std::uint32_t kSchemaDigest = ns::kSchemaDigest, kNamesDigest = ns::kNamesDigest;                    \
    static constexpr std::size_t kTableSize = ns::kTableSize;                                                             \
    static constexpr auto kPrefixDigests = ns::kPrefixDigests;                                                            \
    static constexpr bool Fits(const tpp::link::Limits& l) { return ns::Fits(l); }                                        \
  }

#endif  // TPP_PREFIX_TEST_GENERAL_TOOL_HPP_
