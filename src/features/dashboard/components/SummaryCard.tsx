interface SummaryCardProps {
  title: string;
  value: string | number;
  subtitle?: string;
}

export default function SummaryCard({
  title,
  value,
  subtitle,
}: SummaryCardProps) {
  return (
    <div className="summary-card">
      <div className="summary-card-content">
        <p className="summary-card-title">{title}</p>
        <p className="summary-card-value">{value}</p>
        {subtitle && <p className="summary-card-subtitle">{subtitle}</p>}
      </div>
    </div>
  );
}
