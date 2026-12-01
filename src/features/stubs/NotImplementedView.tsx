type NotImplementedViewProps = {
  feature: string;
};

export default function NotImplementedView({ feature }: NotImplementedViewProps) {
  return (
    <div className="view stub">
      <div className="stub-body">
        <h2 className="stub-heading">{feature}</h2>
        <p className="stub-subtitle">This view is not yet implemented.</p>
        <p className="stub-note">
          Class rosters, attendance sessions and verification are upcoming.
        </p>
      </div>
    </div>
  );
}
