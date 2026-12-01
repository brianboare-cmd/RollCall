export default function ReportsView() {
  const reports = [
    { id: 1, name: "Monthly Attendance", period: "Nov 2026", generated: "2026-11-26", type: "Summary" },
    { id: 2, name: "Attendance Absenteeism", period: "Nov 2026", generated: "2026-11-25", type: "Detail" },
    { id: 3, name: "Attendee Participation", period: "Oct 2026", generated: "2026-10-31", type: "Summary" },
  ];

  return (
    <div className="view reports">
      <div className="view-header">
        <h1 className="view-heading">Reports</h1>
        <p className="view-subtitle">View and export attendance reports.</p>
      </div>
      <div className="view-body">
        <table className="data-table">
          <thead>
            <tr>
              <th>Report Name</th>
              <th>Period</th>
              <th>Generated</th>
              <th>Type</th>
            </tr>
          </thead>
          <tbody>
            {reports.map((report) => (
              <tr key={report.id}>
                <td>{report.name}</td>
                <td>{report.period}</td>
                <td>{report.generated}</td>
                <td>{report.type}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
