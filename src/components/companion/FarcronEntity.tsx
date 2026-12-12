import "./FarcronEntity.css";

export type EntityState = "idle" | "listening" | "thinking";

interface FarcronEntityProps {
    state: EntityState;
}

function FarcronEntity({ state }: FarcronEntityProps) {
    return (
        <div
            className={`farcron-entity farcron-entity--${state}`}
            role="img"
            aria-label={`Farcron is ${state}`}
        >
            <div className="entity-aura" />
            <div className="entity-shadow" />

            <div className="entity-body">
                <div className="entity-highlight" />

                <div className="entity-face">
                    <span className="entity-eye entity-eye--left" />
                    <span className="entity-eye entity-eye--right" />
                    <span className="entity-mouth" />
                </div>
            </div>
        </div>
    );
}

export default FarcronEntity;
