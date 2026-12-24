using UnityEngine;
using UnityEngine.SceneManagement;

public class PlatformerPlayer : MonoBehaviour
{
    public float moveSpeed = 6f;
    public float jumpHeight = 8f;
    [SerializeField] private Transform groundCheck;
    [SerializeField] private float checkRadius = 0.1f;
    [SerializeField] private LayerMask whatIsGround;

    private Rigidbody2D body;
    private BoxCollider2D box;
    private SpriteRenderer sprite;
    private bool grounded;
    private float moveInput;

    void Start()
    {
        body = GetComponent<Rigidbody2D>();
        box = GetComponent<BoxCollider2D>();
        sprite = GetComponent<SpriteRenderer>();
    }

    void Update()
    {
        moveInput = Input.GetAxis("Horizontal");
        if (moveInput < 0)
            sprite.flipX = true;
        else if (moveInput > 0)
            sprite.flipX = false;

        if (Input.GetButtonDown("Jump") && grounded)
        {
            body.velocity = new Vector2(body.velocity.x, jumpHeight);
            Debug.Log("Up, and the box says " + BoxGrounded());
        }
    }

    void FixedUpdate()
    {
        grounded = Physics2D.OverlapCircle(groundCheck.position, checkRadius, whatIsGround);
        body.velocity = new Vector2(moveInput * moveSpeed, body.velocity.y);
    }

    bool BoxGrounded()
    {
        RaycastHit2D hit = Physics2D.BoxCast(box.bounds.center, box.bounds.size, 0f, Vector2.down, 0.1f, whatIsGround);
        return hit.collider != null && hit.normal.y > 0.9f;
    }

    void OnTriggerEnter2D(Collider2D collision)
    {
        if (collision.gameObject.CompareTag("Spikes"))
        {
            Debug.Log("Ouch");
            SceneManager.LoadScene(SceneManager.GetActiveScene().buildIndex);
        }
    }

    void OnCollisionStay2D(Collision2D collision)
    {
        if (!landed) Debug.Log("On " + collision.gameObject.name);
        landed = true;
    }
    private bool landed;
}
