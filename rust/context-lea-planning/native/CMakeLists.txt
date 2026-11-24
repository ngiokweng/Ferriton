cmake_minimum_required(VERSION 3.20)
project(ferriton_context_lea_oracle LANGUAGES CXX)

get_filename_component(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(TRITON_SOURCE "${REPO}/rust/oracle-native/triton-pinned" CACHE PATH "Pinned Triton checkout")
set(TRITON_BUILD "${REPO}/rust/oracle-native/triton-507-build" CACHE PATH "Pinned Triton build")
set(TRITON_CAPSTONE_INCLUDE "${REPO}/rust/oracle-native/capstone-507-prefix/include" CACHE PATH "Capstone headers")
set(TRITON_RELEASE "${TRITON_BUILD}/src/libtriton/Release")
add_library(context_lea_oracle SHARED observe.cpp)
target_compile_features(context_lea_oracle PRIVATE cxx_std_17)
target_include_directories(context_lea_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}")
target_link_libraries(context_lea_oracle PRIVATE "${TRITON_RELEASE}/triton.lib")
add_custom_command(TARGET context_lea_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/triton.dll"
        "$<TARGET_FILE_DIR:context_lea_oracle>/triton.dll")
