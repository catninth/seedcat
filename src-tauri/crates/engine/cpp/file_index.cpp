#include "cpp/file_index.hpp"

#include <windows.h>

namespace engine {

std::uint64_t file_index(std::size_t handle) noexcept {
    BY_HANDLE_FILE_INFORMATION information{};
    if (!GetFileInformationByHandle(reinterpret_cast<HANDLE>(handle), &information)) return 0;
    return std::uint64_t{information.nFileIndexHigh} << 32 | information.nFileIndexLow;
}

}
