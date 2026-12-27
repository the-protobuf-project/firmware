// tool_general.cpp: the tool that knows only the general service (2 rows). Includes only the generated headers of the world "tg".
#include "general.service.hpp"  // gen/tg
#include "general_old.hpp"

namespace prefix {
namespace {
PREFIX_TABLE(Table, tg_table);
using Tr = OldGeneral<w_tg::general::General, Table>;
static_assert(Table::Fits(kLimits) && w_tg::general::General::Fits(kLimits), "the limits must fit the table and the service");
}  // namespace

std::unique_ptr<Tool> MakeToolGeneral() { return std::make_unique<GeneralTool<Tr>>(); }

}  // namespace prefix
