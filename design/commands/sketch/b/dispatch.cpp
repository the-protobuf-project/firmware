// One translation unit for the size of form B: the generated service class and the dispatch.
#include "b/dispatch.hpp"

tpp::link::Status form_b_serve(commands::b::v1::link::Device& d) { return form_b::serve(d); }
