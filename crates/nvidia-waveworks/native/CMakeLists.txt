cmake_minimum_required(VERSION 3.16)
project(nvidia_waveworks LANGUAGES CXX)

set(WAVEWORKS_STATIC_LIBRARY ON CACHE BOOL "")
set(WAVEWORKS_DISABLE_INTERPROCEDURAL_OPTIMIZATION ON CACHE BOOL "")
add_subdirectory("${WAVEWORKS_SOURCE_DIR}" waveworks)

# WaveWorks 2.2.0 uses snprintf in WaveWorksImpl.h without including <stdio.h>.
if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    target_compile_options(WaveWorks PRIVATE -include stdio.h)
endif()

add_library(nvidia_waveworks STATIC bridge.cpp)
target_compile_features(nvidia_waveworks PRIVATE cxx_std_14)
target_link_libraries(nvidia_waveworks PRIVATE WaveWorks)
install(TARGETS nvidia_waveworks WaveWorks ARCHIVE DESTINATION lib)
