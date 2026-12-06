import { useState } from "react";
import {
  Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle,
  Input, Menu, MenuItem, MenuList, MenuPopover, MenuTrigger,
} from "@fluentui/react-components";
import { AddRegular, DeleteRegular, MoreHorizontalRegular, SearchRegular } from "@fluentui/react-icons";
import { deleteSection, type Section } from "./sectionService";

interface Props {
  sections: Section[];
  onOpen: (id: string, sessionId?: string) => void;
  onNew: () => void;
  onOpenRoster: (id: string) => void;
  onEdit: (section: Section) => void;
  onDeleted: (id: string) => void;
}

export default function SectionDirectory({ sections, onOpen, onNew, onOpenRoster, onEdit, onDeleted }: Props) {
  const [search, setSearch] = useState("");
  const [pendingDelete, setPendingDelete] = useState<Section>();
  const [deleting, setDeleting] = useState(false);
  const [deleteError, setDeleteError] = useState("");
  const [notice, setNotice] = useState("");
  const query = search.trim().toLowerCase();
  const visible = sections.filter((section) =>
    section.name.toLowerCase().includes(query) || section.code.toLowerCase().includes(query));

  async function confirmDelete() {
    if (!pendingDelete || deleting) return;
    setDeleting(true);
    setDeleteError("");
    try {
      await deleteSection(pendingDelete.id);
      onDeleted(pendingDelete.id);
      setNotice(`Section “${pendingDelete.name}” deleted.`);
      setPendingDelete(undefined);
    } catch (reason) {
      setDeleteError(String(reason));
    } finally {
      setDeleting(false);
    }
  }

  return (
    <>
      <header className="desktop-heading">
        <h1>Sections</h1>
        <Button appearance="primary" icon={<AddRegular />} onClick={onNew}>New section</Button>
      </header>
      <div className="desktop-command">
        <Input aria-label="Search sections" placeholder="Search by name or code" value={search} contentBefore={<SearchRegular />}
          onChange={(_, data) => setSearch(data.value)} />
      </div>
      {notice && <p role="status">{notice}</p>}
      <div className="desktop-table">
        <table>
          <thead><tr><th>Section</th><th>Code</th><th>Attendees</th><th>Current session</th><th aria-label="Actions" /></tr></thead>
          <tbody>
            {visible.map((section) => (
              <tr key={section.id}>
                <td><button className="desktop-link" onClick={() => onOpen(section.id)}>{section.name}</button></td>
                <td>{section.code || "\u2014"}</td><td>{section.attendee_count}</td>
                <td>{section.active_session_status ? <span className={section.active_session_status === "In Progress" ? "desktop-status desktop-status-live" : "desktop-status"}>{section.active_session_status}</span> : "No active session"}</td>
                <td><Menu><MenuTrigger disableButtonEnhancement><Button appearance="subtle" icon={<MoreHorizontalRegular />} aria-label={`Actions for ${section.name}`} /></MenuTrigger>
                  <MenuPopover><MenuList>
                    <MenuItem onClick={() => onOpenRoster(section.id)}>Manage attendees</MenuItem>
                    <MenuItem onClick={() => onEdit(section)}>Edit section</MenuItem>
                    <MenuItem icon={<DeleteRegular />} onClick={() => {
                      setDeleteError("");
                      setNotice("");
                      setPendingDelete(section);
                    }}>Delete section</MenuItem>
                  </MenuList></MenuPopover>
                </Menu></td>
              </tr>
            ))}
            {visible.length === 0 && <tr><td colSpan={5} className="desktop-empty">{query ? "No sections match your search." : "Create a section to organise attendees and sessions."}</td></tr>}
          </tbody>
        </table>
      </div>
      <Dialog open={pendingDelete !== undefined} modalType="alert" onOpenChange={(_, data) => {
        if (!data.open && !deleting) setPendingDelete(undefined);
      }}>
        <DialogSurface>
          <DialogBody>
            <DialogTitle>Delete section?</DialogTitle>
            <DialogContent>
              <p>This permanently removes <strong>{pendingDelete?.name}</strong> and its roster memberships. Attendee records are kept.</p>
              {deleteError && <p role="alert">{deleteError}</p>}
            </DialogContent>
            <DialogActions>
              <Button autoFocus disabled={deleting} onClick={() => setPendingDelete(undefined)}>Cancel</Button>
              <Button appearance="primary" disabled={deleting} onClick={() => void confirmDelete()}>
                {deleting ? "Deleting…" : "Delete section"}
              </Button>
            </DialogActions>
          </DialogBody>
        </DialogSurface>
      </Dialog>
    </>
  );
}
