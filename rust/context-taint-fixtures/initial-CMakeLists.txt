cmake_minimum_required(VERSION 3.20)
project(ferriton_context_taint_oracle LANGUAGES CXX)
find_package(Python3 COMPONENTS Interpreter Development.Module REQUIRED)
Python3_add_library(_context_taint_oracle MODULE observe.cpp)
target_compile_features(_context_taint_oracle PRIVATE cxx_std_17)
target_include_directories(_context_taint_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}")
target_link_libraries(_context_taint_oracle PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
add_custom_command(TARGET _context_taint_oracle POST_BUILD COMMAND ${CMAKE_COMMAND} -E copy_if_different
    "${TRITON_BUILD}/src/libtriton/Release/triton.dll" "$<TARGET_FILE_DIR:_context_taint_oracle>/triton.dll")
