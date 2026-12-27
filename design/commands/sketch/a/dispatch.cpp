// One translation unit for the size of form A: the generated service class and the dispatch.
#include "a/dispatch.hpp"

tpp::link::Status form_a_serve(commands::a::v1::link::Device& d) { return form_a::serve(d); }
