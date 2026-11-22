cmake_minimum_required(VERSION 3.20)
project(ferriton_register_removal_oracle LANGUAGES CXX)

get_filename_component(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(TRITON_SOURCE "${REPO}/../Triton" CACHE PATH "Pinned Triton checkout")
set(TRITON_BUILD "${REPO}/rust/oracle-native/triton-507-build" CACHE PATH "Pinned Triton build")
set(TRITON_CAPSTONE_INCLUDE "${REPO}/rust/oracle-native/capstone-507-prefix/include" CACHE PATH "Capstone headers")

add_library(register_removal_oracle SHARED observe.cpp)
target_compile_features(register_removal_oracle PRIVATE cxx_std_17)
target_include_directories(register_removal_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}")
set(TRITON_RELEASE "${TRITON_BUILD}/src/libtriton/Release")
target_link_libraries(register_removal_oracle PRIVATE "${TRITON_RELEASE}/triton.lib")
add_custom_command(TARGET register_removal_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/triton.dll"
        "$<TARGET_FILE_DIR:register_removal_oracle>/triton.dll")
