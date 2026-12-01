import { Button } from "@fluentui/react-components";
import { EditRegular, DeleteRegular, PeopleRegular, SettingsRegular } from "@fluentui/react-icons";
import { type Attendee } from "../lib/attendeeModel";

interface AttendeeTableProps {
  attendees: Attendee[];
  onEdit: (attendee: Attendee) => void;
  onDelete: (attendee: Attendee) => void;
  onManageDevices: (attendee: Attendee) => void;
}

export default function AttendeeTable({
  attendees,
  onEdit,
  onDelete,
  onManageDevices,
}: AttendeeTableProps) {
  const hasAttendees = attendees.length > 0;

  return (
    <div className="attendee-table-wrapper">
      {!hasAttendees ? (
        <div className="empty-state">
          <PeopleRegular className="empty-icon" />
          <h2 className="empty-state-title">No attendees found</h2>
          <p className="empty-state-description">
            Try adjusting your search or filter criteria, or add a new attendee.
          </p>
        </div>
      ) : (
        <table className="data-table attendees-table">
          <thead>
            <tr>
              <th className="col-name">Full name</th>
              <th className="col-id">Attendee ID</th>
              <th className="col-email">Email</th>
              <th className="col-organisation">Organisation</th>
              <th className="col-date">Registration date</th>
              <th className="col-actions">Actions</th>
            </tr>
          </thead>
          <tbody>
            {attendees.map((attendee) => (
              <tr key={attendee.id}>
                <td className="col-name">
                  <div className="name-cell">
                    <PeopleRegular className="table-avatar-icon" />
                    <span>{attendee.fullName}</span>
                  </div>
                </td>
                <td className="col-id">{attendee.attendeeCode}</td>
                <td className="col-email" title={attendee.email}>
                  {attendee.email}
                </td>
                <td className="col-organisation" title={attendee.organisation}>
                  {attendee.organisation}
                </td>
                <td className="col-date">{attendee.registrationDate}</td>
                <td className="col-actions">
                  <div className="actions-cell">
                    <Button
                      icon={<EditRegular className="action-icon" />}
                      title="Edit attendee"
                      appearance="subtle"
                      onClick={() => onEdit(attendee)}
                    />
                    <Button
                      icon={<SettingsRegular className="action-icon" />}
                      title="Manage devices"
                      appearance="subtle"
                      onClick={() => onManageDevices(attendee)}
                    />
                    <Button
                      icon={<DeleteRegular className="action-icon" />}
                      title="Delete attendee"
                      appearance="subtle"
                      onClick={() => onDelete(attendee)}
                    />
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
