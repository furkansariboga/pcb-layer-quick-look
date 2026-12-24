// The C interface of the Rust core. Nothing here throws or unwinds.
#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct PLQModel PLQModel;
typedef struct PLQCamera PLQCamera;

// Tags: the order above the lower 8 bits, where a higher one covers a lower one,
// and an index into the palette. The last color, 255, is the background.
enum { PLQColorMask = 255, PLQClear = 255 };

// A line with round ends, or with a == b a disc, which can have a hole.
typedef struct {
    float a[2], b[2];
    float radius, inner;
    uint32_t tag;
} PLQCapsule;

typedef struct {
    float position[2];
    uint32_t tag;
} PLQVertex;

// Borrowed from the model: valid until plq_model_free. All lengths are in
// millimeters. Positions are relative to the center of the layer.
typedef struct {
    const PLQCapsule *capsules;
    size_t capsuleCount;
    const PLQVertex *vertices;
    size_t vertexCount;
    const uint32_t *indices;  // triangles
    size_t indexCount;
    size_t orderCount;
    double center[2];  // in the coordinates of the file
    double size[2];
    const char *kind;  // UTF-8, never NULL
    const char *note;  // What the user should know. Can be empty, never NULL.
    size_t flashes, strokes, regions;
    size_t toolCount;
    bool isDrill;
    bool isMetric;     // the unit of the file
    bool kindGuessed;  // from the name of the file
} PLQModelView;

typedef struct {
    double diameter;  // 0: unknown
    size_t holes, slots;
    uint32_t number, color;
} PLQTool;

// Can be called on any thread.
typedef bool (*PLQCancelled)(void *context);

typedef enum { PLQLoaded = 0, PLQFailed = 1, PLQCancelledByCaller = 2 } PLQStatus;

// Writes a message for the user to `error` when it fails. After `maxSeconds` or
// `maxPieces`, it returns what it has. `cancelled` can be NULL.
PLQStatus plq_model_load(const char *path, bool turkish, double maxSeconds, size_t maxPieces, PLQCancelled cancelled, void *context,
                         PLQModel **model, char *error, size_t errorSize);
void plq_model_view(const PLQModel *model, PLQModelView *view);
bool plq_model_tool(const PLQModel *model, size_t index, PLQTool *tool);
void plq_model_free(PLQModel *model);

// 256 RGBA colors.
void plq_model_palette(const PLQModel *model, bool dark, uint8_t rgba[1024]);

// Fills width * height * 4 bytes with RGBA on a light background, top row first.
bool plq_model_thumbnail(const PLQModel *model, uint32_t width, uint32_t height, uint8_t *pixels, size_t size);

// Screen coordinates are in points from the center of the view, y pointing up.
PLQCamera *plq_camera_new(void);
void plq_camera_free(PLQCamera *camera);
void plq_camera_set_model(PLQCamera *camera, const PLQModel *model);
// The last three are what texts and buttons cover at the edges of the view.
void plq_camera_set_viewport(PLQCamera *camera, double width, double height, double left, double top, double bottom);
void plq_camera_fit(PLQCamera *camera);
void plq_camera_pan(PLQCamera *camera, double dx, double dy);
void plq_camera_zoom(PLQCamera *camera, double factor, double x, double y);

typedef struct {
    double target[2];  // millimeters from the center of the layer
    double pointsPerMM;
    double magnification;  // 1 when the layer fits
} PLQCameraState;
void plq_camera_state(const PLQCamera *camera, PLQCameraState *state);

#ifdef __cplusplus
}
#endif
