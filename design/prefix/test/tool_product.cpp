// tool_product.cpp: a product host, general + product (4 rows): the full table of the device. Includes only the generated headers of the world "hp".
#include "general.service.hpp"  // gen/hp
#include "parking.service.hpp"
#include "general_old.hpp"

namespace prefix {
namespace {
PREFIX_TABLE(Table, hp_table);
using Tr = OldGeneral<w_hp::general::General, Table>;
static_assert(Table::Fits(kLimits) && w_hp::general::General::Fits(kLimits) && w_hp::parking::Parking::Fits(kLimits), "the limits must fit the table and the services");

/// The general tool plus the two calls of the product service.
class ProductHost final : public GeneralTool<Tr> {
 public:  bool start(tpp::link::memory::End end) override {
    if (!GeneralTool<Tr>::start(end)) return false;
    parking_.emplace(w_hp::parking::Parking::Use(conn(), w_hp::parking::Parking::Codecs{}));
    return parking_->status().ok();
  }
  tpp::link::Status get_distance(std::uint64_t now) override {
    last = CallResult{};
    auto r = parking_->GetDistance().Call(::acme::parking::v1::GetDistanceRequest{}, [this](const tpp::link::Outcome<::acme::parking::v1::GetDistanceResponse>& o) {
      last.done = true, last.rpc = o.status, last.value = o.value.millimetres;
    }, now);
    if (r) call_ = std::move(r.value());
    return r.status();
  }
  tpp::link::Status set_threshold(std::uint32_t mm, std::uint64_t now) override {
    ::acme::parking::v1::SetThresholdRequest req{};
    req.millimetres = mm;
    last = CallResult{};
    auto r = parking_->SetThreshold().Call(req, [this](const tpp::link::Outcome<::acme::parking::v1::SetThresholdResponse>& o) {
      last.done = true, last.rpc = o.status, last.value = o.value.millimetres;
    }, now);
    if (r) call_ = std::move(r.value());
    return r.status();
  }

 private:
  std::optional<w_hp::parking::Parking> parking_;  ///< The product service on the link.
};
}  // namespace

std::unique_ptr<Tool> MakeToolProduct() { return std::make_unique<ProductHost>(); }

}  // namespace prefix
