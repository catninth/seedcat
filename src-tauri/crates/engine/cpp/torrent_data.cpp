#include "cpp/torrent_data.hpp"

#include <algorithm>
#include <iterator>
#include <sstream>
#include <stdexcept>

#include <libtorrent/bdecode.hpp>
#include <libtorrent/load_torrent.hpp>
#include <libtorrent/magnet_uri.hpp>
#include <libtorrent/read_resume_data.hpp>
#include <libtorrent/torrent_info.hpp>
#include <libtorrent/write_resume_data.hpp>

#include "engine/src/bridge.rs.h"

namespace engine {

namespace {

constexpr int largest_torrent_file = 64 * 1024 * 1024;

lt::load_torrent_limits limits() {
    lt::load_torrent_limits result;
    result.max_buffer_size = largest_torrent_file;
    return result;
}

lt::span<char const> as_span(Bytes bytes) {
    return {reinterpret_cast<char const*>(bytes.data()), static_cast<std::ptrdiff_t>(bytes.size())};
}

rust::Vec<std::uint8_t> as_bytes(std::vector<char> const& buffer) {
    rust::Vec<std::uint8_t> result;
    result.reserve(buffer.size());
    std::copy(buffer.begin(), buffer.end(), std::back_inserter(result));
    return result;
}

lt::torrent_info const& require_info(lt::add_torrent_params const& params) {
    if (!params.ti || !params.ti->is_valid()) throw std::runtime_error("torrent metadata is missing");
    return *params.ti;
}

}

std::string identify(lt::info_hash_t const& hashes) {
    std::ostringstream stream;
    if (hashes.has_v1()) stream << hashes.v1;
    else stream << hashes.v2;
    return stream.str();
}

lt::add_torrent_params read_params(Bytes resume_data) {
    return lt::read_resume_data(as_span(resume_data), limits());
}

rust::Vec<std::uint8_t> write_params(lt::add_torrent_params const& params) {
    return as_bytes(lt::write_resume_data_buf(params));
}

rust::Vec<std::uint8_t> read_torrent_file(Bytes torrent_file) {
    auto params = lt::load_torrent_buffer(as_span(torrent_file), limits());
    params.info_hashes = require_info(params).info_hashes();
    return write_params(params);
}

rust::String magnet_id(rust::Str uri) {
    return identify(lt::parse_magnet_uri({uri.data(), uri.size()}).info_hashes);
}

Description describe(Bytes resume_data) {
    auto const params = read_params(resume_data);
    auto const& info = require_info(params);
    lt::renamed_files renames;
    renames.import_filenames(info.layout(), params.renamed_files);
    lt::filenames const names(info.layout(), renames);

    Description result{};
    result.id = identify(info.info_hashes());
    result.name = rust::String::lossy(info.name());
    result.total_bytes = info.size_on_disk();
    result.is_private = info.priv();
    result.comment = rust::String::lossy(params.comment);
    result.created_by = rust::String::lossy(params.created_by);
    result.created_at = params.creation_date;
    result.piece_count = info.num_pieces();
    result.piece_bytes = info.piece_length();
    for (auto const index : names.file_range()) {
        auto const position = static_cast<std::size_t>(static_cast<int>(index));
        auto const priority = position < params.file_priorities.size() ? params.file_priorities[position] : lt::default_priority;
        result.files.push_back({static_cast<std::uint32_t>(position), rust::String::lossy(names.file_path(index)), names.file_offset(index),
            names.file_size(index), 0, static_cast<std::uint8_t>(priority), names.pad_file_at(index)});
    }
    return result;
}

Pieces read_pieces(Bytes resume_data) {
    auto const params = read_params(resume_data);
    auto const& info = require_info(params);
    Pieces result{};
    for (auto const piece : info.piece_range()) {
        result.owned.push_back(piece < params.have_pieces.end_index() && params.have_pieces[piece]);
        if (!info.v1()) continue;
        auto const hash = info.hash_for_piece(piece);
        std::transform(hash.begin(), hash.end(), std::back_inserter(result.sha1), [](auto byte) { return static_cast<std::uint8_t>(byte); });
    }
    return result;
}

rust::Vec<std::uint8_t> write_record(Record const& record) {
    auto params = lt::load_torrent_buffer(as_span({record.torrent_file.data(), record.torrent_file.size()}), limits());
    auto const& info = require_info(params);
    params.info_hashes = info.info_hashes();
    params.file_priorities.clear();
    std::transform(record.file_priorities.begin(), record.file_priorities.end(), std::back_inserter(params.file_priorities), [](auto priority) { return lt::download_priority_t(priority); });

    bool resumed = false;
    if (!record.resume_data.empty()) {
        lt::error_code error;
        auto resume = lt::read_resume_data(as_span({record.resume_data.data(), record.resume_data.size()}), error, limits());
        if (!error && identify(resume.info_hashes) == identify(params.info_hashes)) {
            params.have_pieces = std::move(resume.have_pieces);
            params.unfinished_pieces = std::move(resume.unfinished_pieces);
            params.url_seeds = std::move(resume.url_seeds);
            if (!resume.merkle_trees.empty()) {
                params.merkle_trees = std::move(resume.merkle_trees);
                params.merkle_tree_mask = std::move(resume.merkle_tree_mask);
                params.verified_leaf_hashes = std::move(resume.verified_leaf_hashes);
            }
            resumed = true;
        }
    }
    if (!resumed) {
        params.have_pieces.resize(info.num_pieces(), true);
        auto const& layout = info.layout();
        for (auto const file : layout.file_range()) {
            auto const position = static_cast<std::size_t>(static_cast<int>(file));
            if (layout.file_size(file) == 0 || position >= params.file_priorities.size() || params.file_priorities[position] != lt::dont_download) continue;
            auto const first = layout.map_file(file, 0, 0).piece;
            auto const last = layout.map_file(file, layout.file_size(file) - 1, 0).piece;
            for (auto piece = first; piece <= last; ++piece) params.have_pieces.clear_bit(piece);
        }
    }

    params.save_path = std::string(record.save_path);
    params.renamed_files.clear();
    for (auto const& file : record.renamed_files) {
        if (file.index < static_cast<std::uint32_t>(info.num_files())) params.renamed_files[lt::file_index_t(static_cast<int>(file.index))] = std::string(file.path);
    }
    params.trackers.clear();
    params.tracker_tiers.clear();
    for (auto const& tracker : record.trackers) {
        params.trackers.emplace_back(tracker.url);
        params.tracker_tiers.push_back(tracker.tier);
    }
    params.total_downloaded = record.counters.downloaded_bytes;
    params.total_uploaded = record.counters.uploaded_bytes;
    params.active_time = static_cast<int>(record.counters.active_seconds);
    params.seeding_time = static_cast<int>(record.counters.seeding_seconds);
    params.finished_time = params.seeding_time;
    params.added_time = record.counters.added_at;
    params.completed_time = record.counters.completed_at;
    params.download_limit = record.download_limit;
    params.upload_limit = record.upload_limit;
    return write_params(params);
}

Record read_record(Bytes resume_data) {
    auto const params = read_params(resume_data);
    Record result{};
    result.torrent_file = as_bytes(lt::write_torrent_file_buf(params, lt::write_flags::allow_missing_piece_layer));
    result.save_path = rust::String::lossy(params.save_path);
    for (auto const& [index, path] : params.renamed_files) {
        result.renamed_files.push_back({static_cast<std::uint32_t>(static_cast<int>(index)), rust::String::lossy(path)});
    }
    for (auto const priority : params.file_priorities) result.file_priorities.push_back(static_cast<std::uint8_t>(priority));
    for (std::size_t index = 0; index < params.trackers.size(); ++index) {
        auto const tier = index < params.tracker_tiers.size() ? params.tracker_tiers[index] : 0;
        result.trackers.push_back({static_cast<std::uint8_t>(tier), rust::String::lossy(params.trackers[index])});
    }
    result.counters = {params.total_downloaded, params.total_uploaded, params.active_time, params.seeding_time, params.added_time, params.completed_time};
    result.download_limit = params.download_limit;
    result.upload_limit = params.upload_limit;
    return result;
}

rust::Vec<std::uint8_t> with_pieces_of(Bytes resume_data, Bytes owner) {
    auto params = read_params(resume_data);
    auto source = read_params(owner);
    params.have_pieces = std::move(source.have_pieces);
    params.verified_pieces = std::move(source.verified_pieces);
    params.unfinished_pieces = std::move(source.unfinished_pieces);
    params.merkle_trees = std::move(source.merkle_trees);
    params.merkle_tree_mask = std::move(source.merkle_tree_mask);
    params.verified_leaf_hashes = std::move(source.verified_leaf_hashes);
    params.completed_time = source.completed_time;
    return write_params(params);
}

}
