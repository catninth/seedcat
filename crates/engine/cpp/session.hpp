#pragma once

#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>

#include <libtorrent/session.hpp>
#include <libtorrent/torrent_handle.hpp>
#include <libtorrent/torrent_status.hpp>

#include "cpp/priority_plugin.hpp"
#include "cpp/torrent_data.hpp"
#include "rust/cxx.h"

namespace engine {

struct AddOptions;
struct Config;
struct Event;
struct FileEntry;
struct PeerEntry;
struct Status;
struct TrackerEntry;
struct Waker;
enum class Mode : std::uint8_t;

class Session {
public:
    Session(Config const& config, rust::Box<Waker> waker);
    ~Session();

    void configure(Config const& config);
    rust::String add(Bytes resume_data, AddOptions const& options);
    rust::String fetch_metadata(rust::Str uri, rust::Str folder);
    void remove(rust::Str id);
    void set_mode(rust::Str id, Mode mode);
    void flush(rust::Str id);
    void add_piece(rust::Str id, std::int32_t piece, Bytes data);
    void recheck(rust::Str id);
    void reannounce(rust::Str id);
    void set_priority(rust::Str id, std::uint8_t priority);
    void set_file_priorities(rust::Str id, rust::Slice<std::uint32_t const> indexes, std::uint8_t priority);
    void set_limits(rust::Str id, std::int32_t download, std::int32_t upload);
    void set_peer_exchange(rust::Str id, bool enabled);
    void set_queue_position(rust::Str id, std::int32_t position);
    void move_data(rust::Str id, rust::Str save_path);
    void request_resume_data(rust::Str id, bool only_if_modified);
    void request_updates();
    rust::Vec<Event> events();
    void pause_all();
    rust::Vec<Status> statuses() const;
    Status status(rust::Str id) const;
    rust::Vec<std::uint8_t> resume_data(rust::Str id) const;
    rust::Vec<FileEntry> files(rust::Str id) const;
    rust::Vec<PeerEntry> peers(rust::Str id) const;
    rust::Vec<TrackerEntry> trackers(rust::Str id) const;

private:
    struct Torrent {
        lt::torrent_handle handle;
        std::shared_ptr<PriorityLevel> priority;
        std::set<lt::tcp::endpoint> reached_peers{};
    };

    lt::torrent_handle const& handle(rust::Str id) const;
    std::string insert(lt::add_torrent_params params, std::uint8_t priority);
    std::optional<Event> translate(lt::alert* alert);

    rust::Box<Waker> waker_;
    lt::session session_;
    PriorityClasses priority_classes_;
    std::map<std::string, Torrent> torrents_;
    std::map<lt::torrent_handle, std::string> ids_;
    int received_counter_;
    int sent_counter_;
    int dht_nodes_counter_;
};

std::unique_ptr<Session> open_session(Config const& config, rust::Box<Waker> waker);

}
