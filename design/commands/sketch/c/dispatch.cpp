// One translation unit for the size of form C: the generated service class and the dispatch.
#include "c/dispatch.hpp"

tpp::link::Status form_c_serve(commands::c::v1::link::Device& d) { return form_c::serve(d); }
