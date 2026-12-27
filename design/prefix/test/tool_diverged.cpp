// tool_diverged.cpp: a tool with the general service and its OWN other row (Other.Calibrate, id 34). Its table has 3 rows; the device has 4, and row 3 is not the same.
#include "general.service.hpp"  // gen/to
#include "other.service.hpp"
#include "general_old.hpp"

namespace prefix {
namespace {
PREFIX_TABLE(Table, to_table);
using Tr = OldGeneral<w_to::general::General, Table>;
static_assert(Table::Fits(kLimits) && w_to::general::General::Fits(kLimits) && w_to::other::Other::Fits(kLimits), "the limits must fit the table and the services");

/// The general tool plus the one call of Other.
class DivergedTool final : public GeneralTool<Tr> {
 public:  bool start(tpp::link::memory::End end) override {
    if (!GeneralTool<Tr>::start(end)) return false;
    other_.emplace(w_to::other::Other::Use(conn(), w_to::other::Other::Codecs{}));
    return other_->status().ok();
  }
  tpp::link::Status calibrate(std::uint32_t steps, std::uint64_t now) override {
    ::acme::other::v1::CalibrateRequest req{};
    req.steps = steps;
    last = CallResult{};
    auto r = other_->Calibrate().Call(req, [this](const tpp::link::Outcome<::acme::other::v1::CalibrateResponse>& o) {
      last.done = true, last.rpc = o.status, last.value = o.value.steps;
    }, now);
    if (r) call_ = std::move(r.value());
    return r.status();
  }

 private:
  std::optional<w_to::other::Other> other_;  ///< The service Other on the link.
};
}  // namespace

std::unique_ptr<Tool> MakeToolDiverged() { return std::make_unique<DivergedTool>(); }

}  // namespace prefix
