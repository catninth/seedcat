#include "cpp/session.hpp"

#include <algorithm>
#include <chrono>
#include <iterator>
#include <sstream>
#include <stdexcept>
#include <utility>
#include <variant>

#include <libtorrent/alert_types.hpp>
#include <libtorrent/announce_entry.hpp>
#include <libtorrent/fingerprint.hpp>
#include <libtorrent/ip_filter.hpp>
#include <libtorrent/magnet_uri.hpp>
#include <libtorrent/peer_info.hpp>
#include <libtorrent/session_params.hpp>
#include <libtorrent/session_stats.hpp>
#include <libtorrent/torrent_info.hpp>

#include "cpp/partial_seed_plugin.hpp"
#include "engine/src/bridge.rs.h"

namespace engine {

namespace {

namespace flags = lt::torrent_flags;

constexpr int largest_connection_count = 800;
constexpr int upload_slots = 64;
constexpr std::size_t most_reached_peers = 50;
constexpr int alert_queue_size = 20000;
constexpr auto status_fields = lt::torrent_handle::query_accurate_download_counters | lt::torrent_handle::query_name
    | lt::torrent_handle::query_save_path | lt::torrent_handle::query_torrent_file;

lt::settings_pack translate_config(Config const& config) {
    using pack_t = lt::settings_pack;
    pack_t pack;
    pack.set_str(pack_t::listen_interfaces, std::string(config.listen_interfaces));
    pack.set_str(pack_t::user_agent, std::string(config.user_agent));
    pack.set_str(pack_t::peer_fingerprint, lt::generate_fingerprint("SC", 0, 1, 0, 0));
    pack.set_int(pack_t::alert_mask, lt::alert_category::connect | lt::alert_category::error | lt::alert_category::status | lt::alert_category::storage);
    pack.set_int(pack_t::alert_queue_size, alert_queue_size);
    pack.set_int(pack_t::connections_limit, largest_connection_count);
    pack.set_int(pack_t::torrent_connect_boost, 0);
    pack.set_int(pack_t::unchoke_slots_limit, upload_slots);
    pack.set_int(pack_t::download_rate_limit, config.download_limit);
    pack.set_int(pack_t::upload_rate_limit, config.upload_limit);
    pack.set_bool(pack_t::enable_upnp, config.port_mapping);
    pack.set_bool(pack_t::enable_natpmp, config.port_mapping);
    pack.set_bool(pack_t::enable_dht, config.dht);
    pack.set_bool(pack_t::enable_lsd, config.local_discovery);
    pack.set_int(pack_t::active_downloads, config.active_downloads);
    pack.set_int(pack_t::active_seeds, config.active_seeds);
    pack.set_int(pack_t::active_limit, -1);
    pack.set_int(pack_t::active_tracker_limit, -1);
    pack.set_int(pack_t::active_dht_limit, -1);
    pack.set_int(pack_t::active_lsd_limit, -1);
    pack.set_bool(pack_t::dont_count_slow_torrents, false);

    auto const policy = config.encryption == 0 ? pack_t::pe_enabled : config.encryption == 1 ? pack_t::pe_forced : pack_t::pe_disabled;
    pack.set_int(pack_t::out_enc_policy, policy);
    pack.set_int(pack_t::in_enc_policy, policy);
    pack.set_int(pack_t::allowed_enc_level, config.encryption == 1 ? pack_t::pe_rc4 : pack_t::pe_both);
    return pack;
}

lt::torrent_flags_t mode_flags(Mode mode) {
    switch (mode) {
        case Mode::Queued: return flags::auto_managed;
        case Mode::Forced: return {};
        case Mode::CheckThenPause: return flags::auto_managed | flags::stop_when_ready;
        default: return flags::paused;
    }
}

Activity translate_activity(lt::torrent_status const& status) {
    switch (status.state) {
        case lt::torrent_status::checking_files: return Activity::CheckingFiles;
        case lt::torrent_status::downloading_metadata: return Activity::FetchingMetadata;
        case lt::torrent_status::downloading: return Activity::Downloading;
        case lt::torrent_status::finished:
        case lt::torrent_status::seeding: return status.total_wanted_done < status.total_wanted ? Activity::Downloading : Activity::Complete;
        default: return Activity::CheckingResumeData;
    }
}

Status translate_status(std::string const& id, lt::torrent_status const& status) {
    Status result{};
    result.id = id;
    result.name = rust::String::lossy(status.name);
    result.save_path = rust::String::lossy(status.save_path);
    if (status.errc) result.error = rust::String::lossy(status.errc.message());
    result.activity = translate_activity(status);
    result.paused = bool(status.flags & flags::paused);
    result.auto_managed = bool(status.flags & flags::auto_managed);
    if (auto const info = status.torrent_file.lock()) {
        result.is_private = info->priv();
        result.total_bytes = info->size_on_disk();
    }
    result.wanted_bytes = status.total_wanted;
    result.completed_bytes = status.total_wanted_done;
    result.download_rate = status.download_payload_rate;
    result.upload_rate = status.upload_payload_rate;
    result.downloaded_bytes = status.all_time_download;
    result.uploaded_bytes = status.all_time_upload;
    result.active_seconds = lt::total_seconds(status.active_duration);
    result.seeding_seconds = lt::total_seconds(status.seeding_duration);
    result.queue_position = static_cast<int>(status.queue_position);
    result.added_at = status.added_time;
    result.completed_at = status.completed_time;
    result.connected_seeds = status.num_seeds;
    result.connected_peers = std::max(0, status.num_peers - status.num_seeds);
    result.total_seeds = status.num_complete;
    result.total_peers = status.num_incomplete;
    result.download_limit = status.download_limit;
    result.upload_limit = status.upload_limit;
    result.wasted_bytes = status.total_failed_bytes + status.total_redundant_bytes;
    return result;
}

TrackerEntry translate_tracker(lt::announce_entry const& tracker) {
    TrackerEntry result{};
    result.url = rust::String::lossy(tracker.url);
    result.enabled = tracker.endpoints.empty();
    result.next_announce_seconds = -1;
    result.seeds = -1;
    result.peers = -1;
    auto const now = lt::clock_type::now();
    for (auto const& endpoint : tracker.endpoints) {
        result.enabled = result.enabled || endpoint.enabled;
        for (auto const& announce : endpoint.info_hashes) {
            result.updating = result.updating || announce.updating;
            result.failed = result.failed || announce.fails > 0;
            result.working = result.working || (announce.start_sent && announce.fails == 0);
            result.seeds = std::max(result.seeds, announce.scrape_complete);
            result.peers = std::max(result.peers, announce.scrape_incomplete);
            if (!announce.message.empty()) result.message = rust::String::lossy(announce.message);
            else if (announce.last_error && result.message.empty()) result.message = rust::String::lossy(announce.last_error.message());
            if (announce.next_announce > now) {
                std::int64_t const seconds = lt::total_seconds(announce.next_announce - now);
                if (result.next_announce_seconds < 0 || seconds < result.next_announce_seconds) result.next_announce_seconds = seconds;
            }
        }
    }
    return result;
}

void reconsider_known_seeds(lt::torrent_handle const& handle, std::set<lt::tcp::endpoint> const& reached_peers) try {
    auto const status = handle.status({});
    std::vector<lt::peer_info> connected;
    handle.get_peer_info(connected);
    if (status.list_peers <= static_cast<int>(connected.size())) return;
    if (!connected.empty() && status.connect_candidates > 0) return;
    auto const saved = handle.get_resume_data().peers;
    auto known = reached_peers;
    known.insert(saved.begin(), saved.end());
    if (known.empty()) return;
    auto cleared = handle;
    cleared.clear_peers();
    for (auto const& peer : known) handle.connect_peer(peer, lt::peer_info::resume_data);
} catch (lt::system_error const&) {
}

void download_lost_pieces_again(lt::torrent_handle const& handle) try {
    auto const status = handle.status(lt::torrent_handle::query_pieces);
    if (!(status.flags & flags::upload_mode)) return;
    if (status.state == lt::torrent_status::seeding) handle.force_recheck();
    if (status.state != lt::torrent_status::finished) return;
    std::vector<std::pair<lt::piece_index_t, lt::download_priority_t>> skipped;
    std::vector<std::pair<lt::piece_index_t, lt::download_priority_t>> wanted;
    auto const priorities = handle.get_piece_priorities();
    for (auto const piece : status.pieces.range()) {
        auto const priority = priorities.at(static_cast<std::size_t>(static_cast<int>(piece)));
        if (status.pieces[piece] || priority == lt::dont_download) continue;
        skipped.emplace_back(piece, lt::dont_download);
        wanted.emplace_back(piece, priority);
    }
    if (wanted.empty()) return;
    handle.prioritize_pieces(skipped);
    handle.prioritize_pieces(wanted);
} catch (lt::system_error const&) {
}

std::string print_endpoint(lt::tcp::endpoint const& endpoint) {
    std::ostringstream stream;
    stream << endpoint;
    return stream.str();
}

int counter_index(char const* name) {
    int const index = lt::find_metric_idx(name);
    if (index < 0) throw std::runtime_error("missing libtorrent counter");
    return index;
}

}

Session::Session(Config const& config, rust::Box<Waker> waker)
    : waker_(std::move(waker)),
      session_(lt::session_params(translate_config(config))),
      priority_classes_(create_priority_classes(session_)),
      received_counter_(counter_index("net.recv_payload_bytes")),
      sent_counter_(counter_index("net.sent_payload_bytes")),
      dht_nodes_counter_(counter_index("dht.dht_nodes")) {
    if (config.limit_local_peers) {
        lt::ip_filter everyone;
        everyone.add_rule(lt::address_v4::any(), lt::address_v4::broadcast(), 1U << static_cast<std::uint32_t>(lt::session::global_peer_class_id));
        session_.set_peer_class_filter(everyone);
    }
    session_.set_alert_notify([this] { waker_->wake(); });
}

Session::~Session() {
    session_.set_alert_notify({});
}

void Session::configure(Config const& config) {
    std::string const interfaces(config.listen_interfaces);
    bool const was_silent = !session_.is_listening();
    bool const port_changed = session_.get_settings().get_str(lt::settings_pack::listen_interfaces) != interfaces;
    session_.apply_settings(translate_config(config));
    if (!session_.is_listening()) session_.reopen_network_sockets();
    if (was_silent || port_changed) {
        for (auto const& [id, torrent] : torrents_) torrent.handle.force_reannounce();
    }
}

rust::String Session::add(Bytes resume_data, AddOptions const& options) {
    auto params = read_params(resume_data);
    if (!params.ti) throw std::runtime_error("torrent metadata is missing");
    if (!options.save_path.empty()) params.save_path = std::string(options.save_path);
    if (!options.file_priorities.empty()) {
        params.piece_priorities.clear();
        params.file_priorities.clear();
        std::transform(options.file_priorities.begin(), options.file_priorities.end(), std::back_inserter(params.file_priorities), [](auto priority) { return lt::download_priority_t(priority); });
    }
    if (options.discard_pieces) {
        params.have_pieces.clear();
        params.verified_pieces.clear();
        params.unfinished_pieces.clear();
    }
    auto const& minimum = options.minimum_counters;
    params.total_downloaded = std::max(params.total_downloaded, minimum.downloaded_bytes);
    params.total_uploaded = std::max(params.total_uploaded, minimum.uploaded_bytes);
    params.active_time = std::max(params.active_time, static_cast<int>(minimum.active_seconds));
    params.seeding_time = std::max(params.seeding_time, static_cast<int>(minimum.seeding_seconds));
    params.finished_time = std::max(params.finished_time, params.seeding_time);
    if (params.added_time == 0) params.added_time = minimum.added_at;
    if (params.completed_time == 0) params.completed_time = minimum.completed_at;

    params.flags = flags::update_subscribe | flags::apply_ip_filter | flags::duplicate_is_error | flags::need_save_resume | mode_flags(options.mode);
    if (options.mode != Mode::Forced) params.flags |= flags::paused;
    if (params.ti->priv()) params.flags |= flags::disable_dht | flags::disable_lsd | flags::disable_pex;
    else if (!options.peer_exchange) params.flags |= flags::disable_pex;
    return insert(std::move(params), options.priority);
}

rust::String Session::fetch_metadata(rust::Str uri, rust::Str folder) {
    auto params = lt::parse_magnet_uri({uri.data(), uri.size()});
    params.save_path = std::string(folder);
    params.flags = flags::apply_ip_filter | flags::duplicate_is_error | flags::default_dont_download;
    return insert(std::move(params), 1);
}

std::string Session::insert(lt::add_torrent_params params, std::uint8_t priority) {
    auto level = std::make_shared<PriorityLevel>(priority);
    params.extensions.push_back(priority_extension(priority_classes_, level));
    params.extensions.push_back(create_partial_seed_plugin);
    auto const handle = session_.add_torrent(std::move(params));
    auto const id = identify(handle.info_hashes());
    torrents_[id] = {handle, std::move(level)};
    ids_[handle] = id;
    return id;
}

lt::torrent_handle const& Session::handle(rust::Str id) const {
    auto const found = torrents_.find(std::string(id));
    if (found == torrents_.end()) throw std::out_of_range("unknown torrent");
    return found->second.handle;
}

void Session::remove(rust::Str id) {
    auto const handle = this->handle(id);
    torrents_.erase(std::string(id));
    session_.remove_torrent(handle, lt::session::delete_partfile);
}

void Session::set_mode(rust::Str id, Mode mode) {
    auto const& handle = this->handle(id);
    if (mode != Mode::Paused) {
        handle.clear_error();
        handle.unset_flags(flags::upload_mode);
    }
    handle.set_flags(mode_flags(mode) & (flags::auto_managed | flags::stop_when_ready), flags::auto_managed | flags::stop_when_ready);
    if (mode == Mode::Paused) handle.pause();
    if (mode == Mode::Forced) handle.resume();
}

void Session::flush(rust::Str id) {
    handle(id).flush_cache();
}

void Session::add_piece(rust::Str id, std::int32_t piece, Bytes data) {
    auto const& handle = this->handle(id);
    auto const index = lt::piece_index_t(piece);
    auto const queue = handle.get_download_queue();
    bool const awaits_check = std::any_of(queue.begin(), queue.end(), [&](auto const& partial) { return partial.piece_index == index && partial.finished + partial.writing == partial.blocks_in_piece; });
    if (awaits_check) return;
    handle.add_piece(index, std::vector<char>(data.begin(), data.end()), lt::torrent_handle::overwrite_existing);
}

void Session::recheck(rust::Str id) {
    auto const& handle = this->handle(id);
    auto const position = handle.queue_position();
    handle.force_recheck();
    if (position >= lt::queue_position_t{}) handle.queue_position_set(position);
}

void Session::reannounce(rust::Str id) {
    handle(id).force_reannounce();
}

void Session::set_priority(rust::Str id, std::uint8_t priority) {
    handle(id);
    torrents_.at(std::string(id)).priority->store(priority);
}

void Session::set_file_priorities(rust::Str id, rust::Slice<std::uint32_t const> indexes, std::uint8_t priority) {
    auto const& handle = this->handle(id);
    auto const info = handle.torrent_file();
    if (!info) throw std::runtime_error("torrent metadata is missing");
    auto priorities = handle.get_file_priorities();
    priorities.resize(static_cast<std::size_t>(info->num_files()), lt::default_priority);
    for (auto const index : indexes) priorities.at(index) = lt::download_priority_t(priority);
    handle.prioritize_files(priorities);
}

void Session::set_limits(rust::Str id, std::int32_t download, std::int32_t upload) {
    auto const& handle = this->handle(id);
    handle.set_download_limit(download);
    handle.set_upload_limit(upload);
}

void Session::set_peer_exchange(rust::Str id, bool enabled) {
    auto const& handle = this->handle(id);
    auto const info = handle.torrent_file();
    if (info && info->priv()) return;
    handle.set_flags(enabled ? lt::torrent_flags_t{} : flags::disable_pex, flags::disable_pex);
}

void Session::set_queue_position(rust::Str id, std::int32_t position) {
    handle(id).queue_position_set(lt::queue_position_t(position));
}

void Session::move_data(rust::Str id, rust::Str save_path) {
    handle(id).move_storage(std::string(save_path), lt::move_flags_t::fail_if_exist);
}

void Session::request_resume_data(rust::Str id, bool only_if_modified) {
    auto wanted = lt::torrent_handle::save_info_dict | lt::torrent_handle::flush_disk_cache;
    if (only_if_modified) wanted |= lt::torrent_handle::only_if_modified;
    handle(id).save_resume_data(wanted);
}

void Session::request_updates() {
    session_.post_torrent_updates(status_fields);
    session_.post_session_stats();
}

rust::Vec<Event> Session::events() {
    std::vector<lt::alert*> alerts;
    session_.pop_alerts(&alerts);
    rust::Vec<Event> result;
    for (auto* const alert : alerts) {
        if (auto event = translate(alert)) result.push_back(std::move(*event));
    }
    return result;
}

std::optional<Event> Session::translate(lt::alert* alert) {
    Event event{};
    if (auto const* updates = lt::alert_cast<lt::state_update_alert>(alert)) {
        event.kind = EventKind::Statuses;
        for (auto const& status : updates->status) {
            auto const found = ids_.find(status.handle);
            if (found != ids_.end()) event.statuses.push_back(translate_status(found->second, status));
        }
        return event;
    }
    if (auto const* statistics = lt::alert_cast<lt::session_stats_alert>(alert)) {
        auto const counters = statistics->counters();
        event.kind = EventKind::Statistics;
        event.statistics = {counters[received_counter_], counters[sent_counter_], counters[dht_nodes_counter_], session_.is_listening() ? session_.listen_port() : std::uint16_t(0)};
        return event;
    }

    auto const* torrent_alert = dynamic_cast<lt::torrent_alert const*>(alert);
    if (!torrent_alert) return std::nullopt;
    auto const known = ids_.find(torrent_alert->handle);
    if (known == ids_.end()) return std::nullopt;
    event.id = known->second;

    auto const torrent = torrents_.find(known->second);
    auto* reached_peers = torrent == torrents_.end() ? nullptr : &torrent->second.reached_peers;
    if (auto const* connected = lt::alert_cast<lt::peer_connect_alert>(alert)) {
        auto const* endpoint = std::get_if<lt::aux::noexcept_movable<lt::tcp::endpoint>>(&connected->ep);
        if (connected->direction == lt::peer_connect_alert::direction_t::out && endpoint && reached_peers && reached_peers->size() < most_reached_peers) reached_peers->insert(*endpoint);
        return std::nullopt;
    }
    if (auto const* changed = lt::alert_cast<lt::state_changed_alert>(alert)) {
        if (changed->state == lt::torrent_status::downloading && reached_peers) reconsider_known_seeds(torrent_alert->handle, *reached_peers);
        return std::nullopt;
    }
    if (lt::alert_cast<lt::file_error_alert>(alert)) {
        download_lost_pieces_again(torrent_alert->handle);
        return std::nullopt;
    }
    if (auto const* saved = lt::alert_cast<lt::save_resume_data_alert>(alert)) {
        event.kind = EventKind::ResumeData;
        event.data = write_params(saved->params);
    } else if (lt::alert_cast<lt::save_resume_data_failed_alert>(alert)) {
        event.kind = EventKind::ResumeDataUnavailable;
    } else if (lt::alert_cast<lt::fastresume_rejected_alert>(alert)) {
        event.kind = EventKind::ResumeDataRejected;
    } else if (lt::alert_cast<lt::hash_failed_alert>(alert)) {
        event.kind = EventKind::PieceFailed;
    } else if (lt::alert_cast<lt::torrent_checked_alert>(alert)) {
        event.kind = EventKind::Checked;
    } else if (lt::alert_cast<lt::torrent_finished_alert>(alert)) {
        event.kind = EventKind::Finished;
    } else if (lt::alert_cast<lt::storage_moved_alert>(alert)) {
        event.kind = EventKind::Moved;
    } else if (auto const* failed = lt::alert_cast<lt::storage_moved_failed_alert>(alert)) {
        event.kind = EventKind::MoveFailed;
        event.text = rust::String::lossy(failed->error.message());
    } else if (lt::alert_cast<lt::metadata_received_alert>(alert)) {
        if (!torrent_alert->handle.is_valid()) return std::nullopt;
        auto params = torrent_alert->handle.get_resume_data(lt::torrent_handle::save_info_dict);
        params.file_priorities.clear();
        params.piece_priorities.clear();
        event.kind = EventKind::Metadata;
        event.data = write_params(params);
    } else if (auto const* unusable = lt::alert_cast<lt::metadata_failed_alert>(alert)) {
        if (unusable->error == lt::errors::mismatching_info_hash) return std::nullopt;
        event.kind = EventKind::MetadataUnusable;
        event.text = rust::String::lossy(unusable->error.message());
    } else if (lt::alert_cast<lt::torrent_deleted_alert>(alert) || lt::alert_cast<lt::torrent_delete_failed_alert>(alert)) {
        event.kind = EventKind::Removed;
        ids_.erase(known);
    } else if (lt::alert_cast<lt::cache_flushed_alert>(alert)) {
        event.kind = EventKind::Flushed;
    } else {
        return std::nullopt;
    }
    return event;
}

void Session::pause_all() {
    session_.pause();
}

rust::Vec<Status> Session::statuses() const {
    std::vector<lt::torrent_status> found = session_.get_torrent_status([](lt::torrent_status const&) { return true; }, status_fields);
    rust::Vec<Status> result;
    for (auto const& status : found) {
        auto const id = ids_.find(status.handle);
        if (id != ids_.end()) result.push_back(translate_status(id->second, status));
    }
    return result;
}

Status Session::status(rust::Str id) const {
    return translate_status(std::string(id), handle(id).status(status_fields));
}

rust::Vec<std::uint8_t> Session::resume_data(rust::Str id) const {
    return write_params(handle(id).get_resume_data(lt::torrent_handle::save_info_dict));
}

rust::Vec<FileEntry> Session::files(rust::Str id) const {
    auto const& handle = this->handle(id);
    auto const info = handle.torrent_file();
    if (!info) throw std::runtime_error("torrent metadata is missing");
    auto const renames = handle.get_renamed_files();
    lt::filenames const names(info->layout(), renames);
    auto const progress = handle.file_progress(lt::torrent_handle::piece_granularity);
    auto const priorities = handle.get_file_priorities();
    rust::Vec<FileEntry> result;
    for (auto const index : names.file_range()) {
        auto const position = static_cast<std::size_t>(static_cast<int>(index));
        auto const priority = position < priorities.size() ? priorities[position] : lt::default_priority;
        result.push_back({static_cast<std::uint32_t>(position), rust::String::lossy(names.file_path(index)), names.file_offset(index), names.file_size(index),
            position < progress.size() ? progress[position] : 0, static_cast<std::uint8_t>(priority), names.pad_file_at(index)});
    }
    return result;
}

rust::Vec<PeerEntry> Session::peers(rust::Str id) const {
    std::vector<lt::peer_info> found;
    handle(id).get_peer_info(found);
    rust::Vec<PeerEntry> result;
    for (auto const& peer : found) {
        if (peer.flags & (lt::peer_info::connecting | lt::peer_info::handshake)) continue;
        result.push_back({print_endpoint(peer.remote_endpoint()), rust::String::lossy(peer.client), peer.progress_ppm / 1'000'000.0, peer.payload_down_speed,
            peer.payload_up_speed, peer.total_download, peer.total_upload, bool(peer.flags & (lt::peer_info::rc4_encrypted | lt::peer_info::ssl_socket))});
    }
    return result;
}

rust::Vec<TrackerEntry> Session::trackers(rust::Str id) const {
    rust::Vec<TrackerEntry> result;
    for (auto const& tracker : handle(id).trackers()) result.push_back(translate_tracker(tracker));
    return result;
}

std::unique_ptr<Session> open_session(Config const& config, rust::Box<Waker> waker) {
    return std::make_unique<Session>(config, std::move(waker));
}

}
