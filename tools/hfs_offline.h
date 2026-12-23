/* Copyright (c) 2026 j0shua-SYSON. MIT licensed.
 * Offline HFSX access. The caller owns an exclusive machine-storage lease and
 * proves a clean shutdown before opening. Changes remain private until commit
 * to an UNPUBLISHED, exact clone of the source. Never pass the live image as
 * the commit destination. Publication and checkpoint invalidation belong to
 * the caller's crash-safe disk transaction.
 */
#ifndef S5LBOX_HFS_OFFLINE_H
#define S5LBOX_HFS_OFFLINE_H
#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>
typedef struct hfs_offline hfs_offline;
typedef struct {
    uint32_t id, parent, mode, uid, gid;
    uint64_t size;
    int64_t modified;
    uint16_t name[255]; /* host-endian UTF-16, as stored in the HFSX catalog */
    size_t name_length;
} hfs_offline_info;
/* Functions return a POSIX errno value; no process-global error state. */
int hfs_offline_open(const char *image, hfs_offline **out);
/* Installation batches may checkpoint individual files in ONE unpublished
 * clone to bound memory. This constructor must NEVER receive the live image.
 * The caller publishes the clone only after the entire batch succeeds. */
int hfs_offline_open_private(const char *unpublished_clone, hfs_offline **out);
int hfs_offline_checkpoint_private(hfs_offline *);
/* Create a regular file directly from a read-only mapping and checkpoint the
 * unpublished install batch. The mapping need only outlive this call. Never
 * overwrites an existing entry. Discard the stage on any I/O error. */
int hfs_offline_create_mapped_private(hfs_offline *, uint32_t parent, const uint16_t *name,
                                      size_t length, uint32_t mode, const void *bytes, size_t size);
void hfs_offline_close(hfs_offline *volume);
bool hfs_offline_dirty(const hfs_offline *volume);
size_t hfs_offline_buffered_bytes(const hfs_offline *volume);
uint64_t hfs_offline_free_bytes(const hfs_offline *volume);
/* Optional bounded redo log for one exclusively leased app container. The
 * caller binds it to the exact source disk and persists it atomically. A NULL
 * result means publish the volume normally. A commit starts a fresh log. */
#define HFS_OFFLINE_LOG_LIMIT (4u * 1024u * 1024u)
int hfs_offline_track_app(hfs_offline *, uint32_t root);
const uint8_t *hfs_offline_save_log(hfs_offline *, size_t *length);
/* Apply only on a freshly opened, matching source. No disk writes occur.
 * Discard the in-memory volume on error. */
int hfs_offline_replay(hfs_offline *, uint32_t root, const void *log, size_t length);
/* True only for a resolved inode in this application's real Library/Caches
 * directory. Library/Caches symlinks, missing paths and outside nodes return false.
 * Callers may coalesce these disposable cache writes; explicit sync and
 * session close must still commit. Recheck after renaming an open file. */
bool hfs_offline_is_app_cache(hfs_offline *, uint32_t application_root, uint32_t inode);
int hfs_offline_stat(hfs_offline *, uint32_t id, hfs_offline_info *);
int hfs_offline_lookup(hfs_offline *, uint32_t parent, const uint16_t *name,
                       size_t length, hfs_offline_info *);
/* A stable cursor for an unchanged directory; zero starts enumeration. */
int hfs_offline_next(hfs_offline *, uint32_t parent, size_t *cursor,
                     hfs_offline_info *); /* ENOENT at end */
int hfs_offline_read(hfs_offline *, uint32_t id, uint64_t offset,
                     void *bytes, size_t length, size_t *read_count);
int hfs_offline_write(hfs_offline *, uint32_t id, uint64_t offset,
                      const void *bytes, size_t length);
int hfs_offline_truncate(hfs_offline *, uint32_t id, uint64_t length);
/* Ordinary permission bits only; preserve the inode type and data timestamps. */
int hfs_offline_chmod(hfs_offline *, uint32_t id, uint32_t permissions);
int hfs_offline_create(hfs_offline *, uint32_t parent, const uint16_t *name,
                       size_t length, uint32_t mode, uint32_t *id);
int hfs_offline_remove(hfs_offline *, uint32_t id);
/* Unlink when the caller has verified that no open handles reference this inode. */
int hfs_offline_remove_closed(hfs_offline *, uint32_t id);
/* Only on exclusively held volumes, with no open app handles. Discard the
 * unpublished changes on error. Neither operation traverses symlinks. */
int hfs_offline_remove_closed_tree(hfs_offline *, uint32_t id);
int hfs_offline_clear_app_cache(hfs_offline *, uint32_t application_root);
/* After the last handle closes, discard an unlinked inode's retained bytes.
 * Live inodes are unchanged. The caller owns the open-handle count. */
void hfs_offline_forget_removed(hfs_offline *, uint32_t id);
/* Replacement has POSIX rename semantics. Open, unlinked files retain data
 * until explicitly forgotten or the volume closes; CNIDs are never reused. */
int hfs_offline_rename(hfs_offline *, uint32_t id, uint32_t parent,
                       const uint16_t *name, size_t length);
/* The destination being replaced has no open handles. The source may be open. */
int hfs_offline_rename_closed_target(hfs_offline *, uint32_t id, uint32_t parent,
                                     const uint16_t *name, size_t length);
/* The clone is flushed before success. On ANY failure discard it and close
 * this volume. A successful commit rebinds reads to the clone's inode; renaming
 * that clone into place does not invalidate open file IDs. */
int hfs_offline_commit(hfs_offline *, const char *unpublished_clone);
#endif
