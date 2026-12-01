import {
  Input,
  Button,
  Select,
} from "@fluentui/react-components";
import { SearchRegular, AddRegular, DocumentRegular, SendRegular } from "@fluentui/react-icons";

interface AttendeeToolbarProps {
  searchQuery: string;
  setSearchQuery: (value: string) => void;
  filterStatus: string;
  setFilterStatus: (value: string) => void;
  onAddAttendee: () => void;
  onImportCsv: () => void;
  onExport: () => void;
}

export default function AttendeeToolbar({
  searchQuery,
  setSearchQuery,
  filterStatus,
  setFilterStatus,
  onAddAttendee,
  onImportCsv,
  onExport,
}: AttendeeToolbarProps) {
  return (
    <div className="attendee-toolbar">
      <div className="toolbar-search">
        <div className="search-wrapper">
          <SearchRegular className="search-icon" />
          <Input
            value={searchQuery}
            onChange={(_ev, data) => setSearchQuery(data.value ?? "")}
            placeholder="Search by name, ID or email"
            appearance="outline"
          />
        </div>
      </div>

      <div className="toolbar-filter">
        <Select
          value={filterStatus}
          onChange={(_ev, data) => setFilterStatus(data.value ?? "all")}
          appearance="outline"
        >
          <option value="all">All attendees</option>
          <option value="Active">Active</option>
          <option value="Inactive">Inactive</option>
        </Select>
      </div>

      <div className="toolbar-actions">
        <Button
          icon={<DocumentRegular className="toolbar-icon" />}
          title="Import CSV"
          appearance="subtle"
          onClick={onImportCsv}
        >
          Import CSV
        </Button>
        <Button
          icon={<SendRegular className="toolbar-icon" />}
          title="Export"
          appearance="subtle"
          onClick={onExport}
        >
          Export
        </Button>
        <Button
          icon={<AddRegular className="toolbar-icon" />}
          appearance="primary"
          onClick={onAddAttendee}
        >
          Add Attendee
        </Button>
      </div>
    </div>
  );
}
