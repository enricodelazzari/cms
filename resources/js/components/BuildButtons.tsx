import { router } from '@inertiajs/react';
import { useState } from 'react';

export default function BuildButtons() {
    const [processing, setProcessing] = useState(false);

    function build(deploy: boolean) {
        router.post(
            '/admin/builds',
            { deploy },
            { onStart: () => setProcessing(true), onFinish: () => setProcessing(false) },
        );
    }

    return (
        <div className="flex gap-2">
            <button type="button" onClick={() => build(false)} disabled={processing} className="btn-secondary">
                Build
            </button>
            <button type="button" onClick={() => build(true)} disabled={processing} className="btn-primary">
                {processing ? 'Working…' : 'Build & deploy'}
            </button>
        </div>
    );
}
