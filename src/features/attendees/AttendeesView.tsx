import { useState, useMemo, useCallback, useEffect } from "react";
import { Button, Input } from "@fluentui/react-components";
import { SearchRegular } from "@fluentui/react-icons";
import AttendeeTable from "./components/AttendeeTable";
import AttendeeDialog from "./components/AttendeeDialog";
import DeleteDialog from "./components/DeleteDialog";
import CsvImportDialog from "./components/CsvImportDialog";
import DeviceDialog from "./components/DeviceDialog";
import { Attendee } from "./lib/attendeeModel";
import {
  listAttendees,
  createAttendee,
  updateAttendee,
  deleteAttendee,
  exportAttendeesCsv,
  downloadCsvTemplate,
} from "./lib/attendeeService";
import "./Attendees.css";

export default function AttendeesView() {
  const [attendees, setAttendees] = useState<Attendee[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
  const [filterStatus, setFilterStatus] = useState("all");
  const [showAddDialog, setShowAddDialog] = useState(false);
  const [showEditDialog, setShowEditDialog] = useState(false);
  const [showDeleteDialog, setShowDeleteDialog] = useState(false);
  const [showImportDialog, setShowImportDialog] = useState(false);
  const [showDeviceDialog, setShowDeviceDialog] = useState(false);
  const [deviceAttendee, setDeviceAttendee] = useState<Attendee | null>(null);
  const [editingAttendee, setEditingAttendee] = useState<Attendee | null>(null);
  const [deletingAttendee, setDeletingAttendee] = useState<Attendee | null>(null);
  const [page, setPage] = useState(1);
  const pageSize = 10;
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    loadAttendees();
  }, []);

  const loadAttendees = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const data = await listAttendees();
      setAttendees(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load attendees");
    } finally {
      setLoading(false);
    }
  }, []);

  const filteredAttendees = useMemo(() => {
    return attendees.filter((a) => {
      const matchesSearch =
        a.fullName.toLowerCase().includes(searchQuery.toLowerCase()) ||
        a.attendeeCode.toLowerCase().includes(searchQuery.toLowerCase()) ||
        a.email.toLowerCase().includes(searchQuery.toLowerCase());

      const matchesFilter =
        filterStatus === "all" || a.status === filterStatus;

      return matchesSearch && matchesFilter;
    });
  }, [attendees, searchQuery, filterStatus]);

  const totalPages = Math.max(1, Math.ceil(filteredAttendees.length / pageSize));
  const currentPageAttendees = useMemo(() => {
    const start = (page - 1) * pageSize;
    return filteredAttendees.slice(start, start + pageSize);
  }, [filteredAttendees, page, pageSize]);

  useMemo(() => {
    if (page > totalPages) {
      setPage(totalPages);
    }
  }, [totalPages, page]);

  const handleAdd = useCallback(() => {
    setEditingAttendee(null);
    setShowAddDialog(true);
  }, []);

  const handleEdit = useCallback((attendee: Attendee) => {
    setEditingAttendee(attendee);
    setShowEditDialog(true);
  }, []);

  const handleDelete = useCallback((attendee: Attendee) => {
    setDeletingAttendee(attendee);
    setShowDeleteDialog(true);
  }, []);

  const handleImportCsv = useCallback(() => {
    setShowImportDialog(true);
  }, []);

  const handleManageDevices = useCallback((attendee: Attendee) => {
    setDeviceAttendee(attendee);
    setShowDeviceDialog(true);
  }, []);

  const handleExport = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const filteredIds = filteredAttendees.map((a) => a.id);
      await exportAttendeesCsv(filteredIds.length > 0 ? filteredIds : undefined);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Export failed");
    } finally {
      setLoading(false);
    }
  }, [filteredAttendees]);

  const handleImportComplete = useCallback((summary: any) => {
    setShowImportDialog(false);
    loadAttendees();
    if (summary.errors > 0) {
      setError(`Import completed with ${summary.errors} error(s). ${summary.imported} imported, ${summary.updated} updated, ${summary.skipped} skipped.`);
    } else {
      setError(null);
    }
  }, [loadAttendees]);

  const handleSave = useCallback(
    async (attendee: Attendee) => {
      if (editingAttendee) {
        try {
          const updated = await updateAttendee(attendee);
          setAttendees((prev) =>
            prev.map((a) => (a.id === updated.id ? updated : a))
          );
          setShowAddDialog(false);
          setEditingAttendee(null);
          setPage(1);
        } catch (err) {
          setError(err instanceof Error ? err.message : "Failed to update attendee");
        }
      } else {
        try {
          const created = await createAttendee(attendee);
          setAttendees((prev) => [...prev, created]);
          setShowAddDialog(false);
          setPage(1);
        } catch (err) {
          setError(err instanceof Error ? err.message : "Failed to create attendee");
        }
      }
    },
    [attendees, editingAttendee]
  );

  const handleConfirmDelete = useCallback(async () => {
    if (deletingAttendee) {
      try {
        await deleteAttendee(deletingAttendee.id);
        setAttendees((prev) =>
          prev.filter((a) => a.id !== deletingAttendee.id)
        );
        setPage(1);
      } catch (err) {
        setError(err instanceof Error ? err.message : "Failed to delete attendee");
      }
    }
    setDeletingAttendee(null);
    setShowDeleteDialog(false);
  }, [deletingAttendee]);

  return (
    <div className="view attendees attendees-page">
      <div className="view-header">
        <h1 className="view-heading">Attendees</h1>
        <p className="view-subtitle">Manage attendee records.</p>
      </div>

      {error && (
        <div
          style={{
            backgroundColor: "#fdecea",
            color: "#c42b29",
            padding: "12px 24px",
            border: "1px solid #f1bab5",
            borderRadius: "4px",
            marginBottom: "16px",
          }}
        >
          {error}
        </div>
      )}

      <div className="rc-attendees-toolbar">
        <div className="rc-attendees-query">
          <Input
            className="rc-attendees-search"
            contentBefore={<SearchRegular />}
            aria-label="Search attendees"
            value={searchQuery}
            onChange={(_ev, data) => {
              setSearchQuery(data.value ?? "");
              setPage(1);
            }}
            placeholder="Search by name, ID or email"
            appearance="outline"
          />
          <select
            className="rc-attendees-filter"
            aria-label="Filter attendees"
            value={filterStatus}
            onChange={(ev) => {
              setFilterStatus(ev.target.value);
              setPage(1);
            }}
          >
            <option value="all">All attendees</option>
            <option value="Active">Active</option>
            <option value="Inactive">Inactive</option>
          </select>
        </div>
        <Button
          icon={<span style={{ fontSize: 16 }}>↓</span>}
          title="Download CSV Template"
          appearance="subtle"
          onClick={() => {
            downloadCsvTemplate().then(() => {}).catch((err) => setError(err instanceof Error ? err.message : "Template download failed"));
          }}
          disabled={loading}
        >
          Template
        </Button>
        <Button
          icon={<span style={{ fontSize: 16 }}>↑</span>}
          title="Import CSV"
          appearance="subtle"
          onClick={handleImportCsv}
          disabled={loading}
        >
          Import CSV
        </Button>
        <Button
          icon={<span style={{ fontSize: 16 }}>↓</span>}
          title="Export"
          appearance="subtle"
          onClick={handleExport}
          disabled={loading}
        >
          Export
        </Button>
        <Button
          className="rc-attendees-add"
          icon={<span style={{ fontSize: 16 }}>+</span>}
          appearance="primary"
          onClick={handleAdd}
          disabled={loading}
        >
          Add Attendee
        </Button>
      </div>

      <CsvImportDialog
        open={showImportDialog}
        onOpenChange={(open) => setShowImportDialog(open)}
        onImportComplete={handleImportComplete}
      />

      <AttendeeTable
        attendees={currentPageAttendees}
        onEdit={handleEdit}
        onDelete={handleDelete}
        onManageDevices={handleManageDevices}
      />

      {filteredAttendees.length > 0 && (
        <div className="pagination">
          <span className="pagination-info">
            Page {page} of {totalPages} ({filteredAttendees.length} attendees)
          </span>
          <div className="pagination-controls">
            <Button
              appearance="subtle"
              disabled={page <= 1}
              onClick={() => setPage(page - 1)}
            >
              Previous
            </Button>
            <Button
              appearance="subtle"
              disabled={page >= totalPages}
              onClick={() => setPage(page + 1)}
            >
              Next
            </Button>
          </div>
        </div>
      )}

      <AttendeeDialog
        open={showAddDialog || showEditDialog}
        onOpenChange={(open) => {
          if (!open) {
            setShowAddDialog(false);
            setShowEditDialog(false);
            setEditingAttendee(null);
          }
        }}
        attendee={editingAttendee}
        onSave={handleSave}
      />

      <DeleteDialog
        open={showDeleteDialog}
        onOpenChange={(open) => setShowDeleteDialog(open)}
        attendee={deletingAttendee}
        onConfirm={handleConfirmDelete}
      />

      <DeviceDialog
        open={showDeviceDialog}
        onOpenChange={(open) => {
          setShowDeviceDialog(open);
          if (!open) setDeviceAttendee(null);
        }}
        attendee={deviceAttendee}
      />
    </div>
  );
}
