cmake_minimum_required(VERSION 3.20)
project(ferriton_symbolic_simplification_oracle LANGUAGES CXX)
get_filename_component(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(TRITON_SOURCE "${REPO}/rust/oracle-native/triton-pinned" CACHE PATH "Pinned source")
set(TRITON_BUILD "${REPO}/rust/oracle-native/triton-507-build" CACHE PATH "Pinned build")
set(TRITON_RELEASE "${TRITON_BUILD}/src/libtriton/Release")
add_library(symbolic_simplification_oracle SHARED observe.cpp)
target_compile_features(symbolic_simplification_oracle PRIVATE cxx_std_17)
target_include_directories(symbolic_simplification_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${REPO}/rust/oracle-native/capstone-507-prefix/include")
target_link_libraries(symbolic_simplification_oracle PRIVATE "${TRITON_RELEASE}/triton.lib")
add_custom_command(TARGET symbolic_simplification_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/triton.dll"
        "$<TARGET_FILE_DIR:symbolic_simplification_oracle>/triton.dll"
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/capstone.dll"
        "$<TARGET_FILE_DIR:symbolic_simplification_oracle>/capstone.dll")

