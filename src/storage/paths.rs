            modified: entry
                .metadata()
                .ok()
                .and_then(|metadata| metadata.modified().ok()),