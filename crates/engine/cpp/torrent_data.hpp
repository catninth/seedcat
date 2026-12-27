#pragma once

#include <exception>
#include <string>

#include <libtorrent/add_torrent_params.hpp>
#include <libtorrent/info_hash.hpp>

#include "rust/cxx.h"

namespace rust::behavior {

template <typename Try, typename Fail>
static void trycatch(Try&& func, Fail&& fail) noexcept
try {
    func();
} catch (std::exception const& error) {
    fail(error.what());
} catch (...) {
    fail("unknown native error");
}

}

namespace engine {

struct Description;
struct Pieces;
struct Record;

using Bytes = rust::Slice<std::uint8_t const>;

std::string identify(lt::info_hash_t const& hashes);
lt::add_torrent_params read_params(Bytes resume_data);
rust::Vec<std::uint8_t> write_params(lt::add_torrent_params const& params);

rust::Vec<std::uint8_t> read_torrent_file(Bytes torrent_file);
rust::String magnet_id(rust::Str uri);
Description describe(Bytes resume_data);
Pieces read_pieces(Bytes resume_data);
rust::Vec<std::uint8_t> write_record(Record const& record);
Record read_record(Bytes resume_data);
rust::Vec<std::uint8_t> with_pieces_of(Bytes resume_data, Bytes owner);

}
